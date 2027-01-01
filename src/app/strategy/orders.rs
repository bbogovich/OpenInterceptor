//! # The boxes beside the star map
//!
//! What the map's own boxes say and do (drawn by `app::side_box`, placed by the skin's
//! `dialog.boxes`): the **alert** about a sighting, a squadron's **orders**, the box of an
//! **object** of the map, and the one that stays up while a **new base**'s site is chosen.
//! Their texts are the campaign's `words:`.
//!
//! Every method here answers `None` when the skin does not place its box, so that the
//! caller asks with an ordinary prompt.

use super::*;
use crate::app::side_box::{self, Content, Line};
use crate::app::widgets::{contains, keys};

/// A text of the original's with its `%s` or `%d` (or ours) filled in.
fn with(text: &str, value: &str) -> String {
    text.replacen("%s", value, 1).replacen("%d", value, 1)
}

/// `text` with `{foe}` as the words call faction `id`: its `called`, else its name.
fn with_foe(text: &str, rules: &crate::content::rules::Ruleset, id: &str) -> String {
    let faction = rules.faction_id(id).map(|f| rules.faction(f));
    text.replace("{foe}", faction.map_or("the enemy", |f| f.called.as_deref().unwrap_or(&f.name)))
}

/// The hostile ships a mission can bring, a line for each class: `RAIDER`, `RAIDER x3`,
/// `RAIDER x2-4`. `stances` are the campaign's relations, over the factions' own.
fn expected(
    rules: &crate::content::rules::Ruleset,
    m: &crate::content::mission::MissionDef,
    stances: &[(String, bool)],
) -> Vec<String> {
    let mut out: Vec<(String, u32, u32)> = Vec::new();
    for role in &m.roles {
        let Some(id) = role.classes.iter().find_map(|c| rules.ship_id(c)) else { continue };
        let faction = role.faction.as_deref().and_then(|f| rules.faction_id(f)).unwrap_or(rules.ship(id).faction);
        let hostile = stances.iter().find(|(f, _)| rules.faction_id(f) == Some(faction)).is_none_or(|(_, h)| *h);
        if !hostile {
            continue;
        }
        let name = rules.ship(id).name.to_uppercase();
        match out.iter_mut().find(|(n, ..)| *n == name) {
            Some(o) => (o.1, o.2) = (o.1 + role.count.0, o.2 + role.count.1),
            None => out.push((name, role.count.0, role.count.1)),
        }
    }
    out.into_iter()
        .map(|(name, few, many)| match (few, many) {
            (a, b) if a != b => format!("{name} x{a}-{b}"),
            (1, _) => name,
            (n, _) => format!("{name} x{n}"),
        })
        .collect()
}

impl StrategyScreen {
    /// `--map-box` (testbed, for screenshots): opens a box of the map on a contact staged
    /// near the first base; for the orders and the arrival, with that base's craft sent after it.
    pub fn map_box(&mut self, ctx: &AppContext, name: &str) {
        let Some(def) = ctx.content.rules.strategy.as_ref() else { return };
        let Some(here) = self.campaign.bases.first().map(|b| self.campaign.systems[b.system].pos) else { return };
        let id = 9001;
        // One that makes for the base, if there is such a raid (its course is drawn).
        let raid = def.raids.iter().position(|r| r.en_route.is_some()).unwrap_or(0);
        self.campaign.contacts.push(crate::campaign::Contact {
            id,
            raid,
            pos: [here[0] + 800.0, here[1] + 700.0],
            dest: here,
            target_base: Some(0),
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        });
        self.sel = Some(Sel::Contact(id));
        // (The alert finds the craft at home, ready to be sent.)
        let away = matches!(name, "orders" | "arrival");
        let craft: Vec<usize> = (0..self.campaign.craft.len()).filter(|_| away).collect();
        let sent = craft.iter().filter(|&&k| self.campaign.intercept(def, id, &[k]).is_ok()).count();
        match name {
            "alert" => {
                self.sighted = Some(id);
                (self.banner, self.banner_kind) = (Some("Contact".into()), NoticeKind::Contact);
            }
            "orders" if sent > 0 => {
                self.sel = self.campaign.battle_party(def, id).first().map(|&k| Sel::Craft(k));
                self.menu_open = true;
            }
            "arrival" if sent > 0 => self.battle = Some(id),
            "new_base" => (self.placing, self.site_why) = (true, None),
            _ => self.menu_open = true,
        }
    }

    /// Draws box `name` and returns the button chosen by the mouse, Enter (the first) or
    /// Esc (the last). Outer `None`: the skin has no such box.
    fn placed(&mut self, ctx: &AppContext, input: &Input, name: &str, c: &Content) -> Option<Option<usize>> {
        ctx.ui.skin.dialog.as_ref()?.box_style(name)?;
        ctx.ui.focus.layer(name);
        // Another box starts at the top of its list.
        if self.side.0 != name || self.side.1 != c.title {
            self.side = (name.to_string(), c.title.clone(), 0);
        }
        let hit = side_box::show(&ctx.ui, input, name, c, &mut self.side.2)?;
        if hit.is_some() {
            play_ui(ctx, None, ctx.ui.skin.sounds.text_button.as_deref());
        }
        let labels: Vec<&str> = c.labels().collect();
        Some(hit.or_else(|| keys(input, &labels)))
    }

    /// A sighting: send craft, look at it, or let it be.
    pub(super) fn alert_box(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let id = self.sighted.filter(|_| self.banner_kind == NoticeKind::Contact)?;
        let contact = self.campaign.contacts.iter().find(|c| c.id == id)?;
        let (pos, raid) = (contact.pos, &def.raids[contact.raid]);
        let w = &def.words;
        let text = with_foe(raid.sighted.as_ref().unwrap_or(&w.alert_text), &ctx.content.rules, &raid.faction);
        // One found again after it was lost says so.
        let again = self.campaign.reacquired(id).then(|| with(&w.reacquired, &raid.name));
        let text = self.campaign.attack_text(def, id).or(again).unwrap_or(text);
        let mut buttons = vec![w.launch_mission.clone(), w.centre_on_site.clone()];
        // (Where every notice drops the clock there is nothing to choose.)
        let asks = def.clock.notices != NoticeClock::Drop;
        if asks {
            buttons.push(w.alert_slow.clone());
        }
        buttons.push(w.ignore.clone());
        let last = buttons.len() - 1;
        let c = Content { title: w.alert_title.clone(), text, buttons, ..Default::default() };
        if let Some(k) = self.placed(ctx, input, "alert", &c)? {
            self.banner = None;
            self.banner_kind = NoticeKind::Other;
            self.sighted = None;
            match k {
                _ if k == last => {}
                0 | 1 => {
                    self.speed = def.clock.on_event;
                    self.sel = Some(Sel::Contact(id));
                    self.centre_map(pos);
                    if k == 0 {
                        self.act(def, Act::Intercept(id));
                    }
                }
                _ => self.speed = def.clock.on_event,
            }
        }
        Some(Next::Stay)
    }

    /// A squadron has lost sight of its target: where is it to go? `None`: none has.
    pub(super) fn lost_box(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<()> {
        let (k, contact) = self.lost.front().cloned()?;
        // (It may have come home, or been lost itself, while another box was up.)
        if self.campaign.craft.get(k).is_none_or(|c| c.away.is_none()) {
            self.lost.pop_front();
            return Some(());
        }
        let squad = self.campaign.squadron(k);
        let name = self.squadron_name(def, &squad);
        let w = &def.words;
        // Without a word from its base (`launch.orders_need`) it can only fly on.
        let mut buttons = vec![w.last_known.clone()];
        if self.campaign.can_order(def, k).is_ok() {
            buttons =
                vec![w.return_to_base.clone(), w.last_known.clone(), w.new_destination.clone(), w.patrol_here.clone()];
        }
        let c = Content {
            title: w.orders_title.clone(),
            heading: name.clone(),
            text: with(&with(&w.lost_contact, &name), &contact),
            framed: true,
            list: Some((w.ship_status.clone(), self.squadron_lines(def, &squad))),
            buttons: buttons.clone(),
            ..Default::default()
        };
        // Esc leaves it on its way, as it is.
        let quiet = Input { escape: false, ..*input };
        let chosen = match self.placed(ctx, &quiet, "orders", &c) {
            Some(chosen) => chosen,
            None => {
                let labels: Vec<&str> = buttons.iter().map(String::as_str).collect();
                ask(ctx, &quiet, "other", &c.title, &c.text.replace('~', "\n"), &labels)
            }
        };
        let done = if input.escape { Some(1.min(buttons.len() - 1)) } else { chosen };
        if let Some(i) = done {
            self.lost.pop_front();
            match (buttons.len(), i) {
                (1, _) | (_, 1) => {}
                (_, 0) => self.act(def, Act::Recall(k, false)),
                (_, 2) => self.act(def, Act::Retarget(k)),
                _ => self.act(def, Act::PatrolHere(k)),
            }
        }
        Some(())
    }

    /// What squadron `squad` is called: the campaign's squadrons out now, counted by their
    /// first craft.
    pub(super) fn squadron_name(&self, def: &StrategyDef, squad: &[usize]) -> String {
        let c = &self.campaign;
        let lead = squad.first().copied().unwrap_or(0);
        let first = |k: &usize| c.squadron(*k).first() == Some(k);
        let n = (0..=lead.min(c.craft.len().saturating_sub(1))).filter(first).count().max(1);
        with(&def.words.squadron, &n.to_string())
    }

    /// The craft of a squadron for its box: each with its pilot and its state.
    fn squadron_lines(&self, def: &StrategyDef, squad: &[usize]) -> Vec<Line> {
        let c = &self.campaign;
        let mut out = Vec::new();
        for &j in squad {
            let hull = c.craft[j].condition.map_or(1.0, |d| d[0]);
            out.push(Line::head(c.craft[j].name.clone()));
            out.push(Line::plain(c.flown_by(def, j, "no pilot")));
            out.push(Line::plain(if hull > 0.995 {
                def.words.sound.clone()
            } else {
                format!("Hull {:.0} %", hull * 100.0)
            }));
        }
        out
    }

    /// The orders of the squadron craft `k` flies in, chosen on the map.
    pub(super) fn squadron_box(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input, k: usize) -> Option<()> {
        let squad = self.campaign.squadron(k);
        let (_, text, acts) = self.squadron_info(def, k);
        // (The facts of each craft are in the list below it.)
        let craft = squad.len();
        let text: Vec<&str> = text.lines().enumerate().filter(|(i, _)| *i == 0 || *i > craft).map(|(_, l)| l).collect();
        let mut buttons: Vec<String> = acts.iter().map(|(_, a)| self.order_name(def, *a)).collect();
        buttons.push(def.words.close.clone());
        let c = Content {
            title: def.words.orders_title.clone(),
            heading: self.squadron_name(def, &squad),
            text: text.join("~"),
            framed: true,
            list: Some((def.words.ship_status.clone(), self.squadron_lines(def, &squad))),
            buttons,
            ..Default::default()
        };
        if let Some(i) = self.placed(ctx, input, "orders", &c)? {
            self.menu_open = false;
            if let Some((_, act)) = acts.get(i) {
                self.act(def, *act);
            }
        }
        Some(())
    }

    /// An order's button, in the campaign's words.
    fn order_name(&self, def: &StrategyDef, act: Act) -> String {
        let w = &def.words;
        match act {
            Act::Recall(_, false) => w.return_to_base.clone(),
            Act::Recall(_, true) => w.return_slow.clone(),
            Act::Retarget(_) => w.new_destination.clone(),
            Act::PatrolHere(_) => w.patrol_here.clone(),
            Act::Intercept(_) | Act::Attack(_) => w.launch_mission.clone(),
            _ => String::new(),
        }
    }

    /// A squadron has reached contact `id`: fly the battle, or give other orders.
    pub(super) fn arrival_box(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input, id: u32) -> Option<Next> {
        /// What a button does.
        #[derive(Clone, Copy, PartialEq)]
        enum Do {
            Attack,
            Resolve,
            Turn,
            Return(bool),
            Leave,
        }
        let party = self.campaign.battle_party(def, id);
        let lead = *party.first()?;
        let w = &def.words;
        let mut choices = vec![(w.attack.clone(), Do::Attack)];
        if !self.campaign.must_fly(def, id) {
            choices.push((w.auto_resolve.clone(), Do::Resolve));
        }
        // Out of touch with its base, or without fuel, it can only fight or let go.
        // (Nor do craft leave a base under attack: they fight for it or give it up.)
        let siege = self.campaign.siege_of(id);
        if siege.is_none() && self.campaign.can_order(def, lead).is_ok() {
            choices.push((w.new_destination.clone(), Do::Turn));
            choices.push((w.return_to_base.clone(), Do::Return(false)));
            if def.clock.notices != NoticeClock::Drop {
                choices.push((w.return_slow.clone(), Do::Return(true)));
            }
        } else {
            choices.push((w.break_off.clone(), Do::Leave));
        }
        let squad = self.campaign.squadron(lead);
        let name = self.squadron_name(def, &squad);
        let c = Content {
            title: w.orders_title.clone(),
            text: match siege {
                Some((b, _)) => format!(
                    "{} is under attack. {} of your craft can defend it.",
                    self.campaign.bases[b].name,
                    party.len()
                ),
                None => with(&with_foe(&w.in_range, &ctx.content.rules, self.flown_for(def, id)), &name),
            },
            heading: name,
            framed: true,
            list: Some((w.ship_status.clone(), self.squadron_lines(def, &squad))),
            buttons: choices.iter().map(|(t, _)| t.clone()).collect(),
            ..Default::default()
        };
        // (Esc is not an order here: a battle must not be left by a stray key.)
        let quiet = Input { escape: false, ..*input };
        let Some(k) = self.placed(ctx, &quiet, "orders", &c)? else { return Some(Next::Stay) };
        match choices[k].1 {
            Do::Resolve => self.auto_resolve(ctx, def, id, &party),
            Do::Attack => {
                self.battle = None;
                if let Some(m) = self.campaign.battle_mission(def, id) {
                    return Some(self.fly(def, lead, m, PendingBattle::Contact(id)));
                }
                self.say("No craft can reach it.");
            }
            Do::Turn => {
                self.battle = None;
                self.act(def, Act::Retarget(lead));
            }
            Do::Return(slow) => {
                self.battle = None;
                self.act(def, Act::Recall(lead, slow));
            }
            Do::Leave => self.break_off(def, id),
        }
        Some(Next::Stay)
    }

    /// The faction whose craft contact `id` is.
    fn flown_for<'a>(&self, def: &'a StrategyDef, id: u32) -> &'a str {
        self.campaign.contacts.iter().find(|c| c.id == id).map_or("", |c| def.raids[c.raid].faction.as_str())
    }

    /// Lets contact `id` go.
    pub(super) fn break_off(&mut self, def: &StrategyDef, id: u32) {
        self.battle = None;
        self.campaign.battle_result(def, id, "retreat", &[], 0);
        self.say("Broke off the interception.");
    }

    /// The box about the chosen object: its facts, and what can be done about it.
    pub(super) fn object_box(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<()> {
        let sel = self.sel?;
        if let Sel::Craft(k) = sel {
            return self.squadron_box(ctx, def, input, k);
        }
        let (name, text, mut acts) = self.info(def);
        acts.truncate(5);
        let mut said: Vec<String> = Vec::new();
        if let Sel::Contact(id) = sel {
            // What is known to fly there, one line for each kind.
            let mission = self.campaign.battle_mission(def, id);
            let rules = &ctx.content.rules;
            if let Some(m) = mission.and_then(|m| rules.missions.iter().find(|x| x.id == m)) {
                said.extend(expected(rules, m, &self.stances(def)));
            }
        }
        said.extend(text.split(". ").map(|s| s.trim().trim_end_matches('.').to_string()).filter(|s| !s.is_empty()));
        let details = ctx.content.rules.screens.iter().flat_map(|s| &s.items).find_map(|w| w.details.as_ref());
        let say = |t: &str| ctx.content.text.resolve(t).unwrap_or_else(|k| k);
        let kinds = self.describe(def, sel).map(|what| {
            what.map(|x| match x {
                Ok(kind) => details.map_or(kind.replace('_', " "), |d| say(d.name(kind))),
                Err(text) => say(&text),
            })
        });
        let [object, class, owner] = kinds.unwrap_or_default();
        let headings: Vec<String> = def.words.object_headings.split('|').map(say).collect();
        // (Its class may be how it stands, which its text says first.)
        said.retain(|s| *s != class);
        let mut lines = Vec::new();
        for (k, values) in [vec![object], vec![name], vec![class], vec![owner], said].into_iter().enumerate() {
            if values.iter().all(String::is_empty) {
                continue;
            }
            lines.push(Line::head(headings.get(k).cloned().unwrap_or_default()));
            lines.extend(values.into_iter().map(Line::plain));
        }
        let c = Content {
            title: def.words.object_title.clone(),
            list: Some((String::new(), lines)),
            buttons: acts.iter().map(|(l, _)| l.clone()).collect(),
            foot: vec![def.words.close.clone()],
            ..Default::default()
        };
        if let Some(k) = self.placed(ctx, input, "object", &c)? {
            self.menu_open = false;
            self.placing = false;
            if let Some((_, act)) = acts.get(k) {
                self.act(def, *act);
            }
        }
        Some(())
    }

    /// The box that stays up while a new base's site is chosen on the map: the price, the
    /// money, and a way out.
    pub(super) fn site_box(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<()> {
        self.price_bases(def);
        let t = def.base_types.iter().position(|t| t.capital.is_none())?;
        let price = self.base_prices.get(t).copied().unwrap_or(def.base_types[t].cost as f64);
        self.find_sites(def, t);
        let w = &def.words;
        // Why the star clicked last will not do; else what to do, and what the rings mean.
        let marked =
            def.map.site_colour.map(|_| if self.sites.is_empty() { &w.new_base_none } else { &w.new_base_marked });
        let what = match (&self.site_why, marked) {
            (Some(why), _) => why.clone(),
            (None, Some(m)) => format!("{}~{m}", w.new_base_text),
            (None, None) => w.new_base_text.clone(),
        };
        let text = [what, with(&w.new_base_cost, &money(price)), with(&w.new_base_funds, &money(self.campaign.money))];
        let c = Content {
            title: w.new_base_title.clone(),
            text: text.join("~"),
            buttons: vec![w.cancel.clone()],
            ..Default::default()
        };
        // It shares the screen with the map: only the mouse presses its button.
        if side_box::show(&ctx.ui, input, "new_base", &c, &mut 0)?.is_some() {
            play_ui(ctx, None, ctx.ui.skin.sounds.text_button.as_deref());
            (self.placing, self.site_why) = (false, None);
        }
        Some(())
    }

    /// Works out which stars can take a new base of type `t`, when that may have changed: the
    /// clock (a probe may have found a lane), the bases or the money.
    pub(super) fn find_sites(&mut self, def: &StrategyDef, t: usize) {
        let c = &mut self.campaign;
        let key = (c.hours as u32, c.bases.len(), c.money as i64);
        if self.sites_key != Some(key) {
            self.sites_key = Some(key);
            self.sites =
                (0..c.systems.len()).filter(|&s| !c.systems[s].hidden && c.can_build_base(def, t, s).is_ok()).collect();
        }
    }

    /// A click on the map while a new base's site is chosen: asks whether to build at that
    /// star, or says why no base can stand there. `false`: the campaign has several types of
    /// base, so the star's own menu offers them.
    pub(super) fn site_chosen(&mut self, def: &StrategyDef, found: Option<Sel>) -> bool {
        let mut types = def.base_types.iter().enumerate().filter(|(_, t)| t.capital.is_none());
        let (Some((t, bt)), None) = (types.next(), types.next()) else { return false };
        // Whatever lies at a star (a mine, a probe, a squadron) stands for the star itself.
        let Some(s) = found.and_then(|sel| self.system_of(def, sel)) else {
            self.say("Click a star to build the new base there");
            return true;
        };
        self.sel = Some(Sel::System(s));
        self.system = Some(s);
        match self.campaign.can_build_base(def, t, s) {
            Ok(price) => {
                let days = (bt.build_time / 24.0).ceil();
                let place = &self.campaign.systems[s].name;
                let text = format!("Build a {} at {place}?~Cost: ${}~Ready in {days:.0} days", bt.name, money(price));
                self.confirm = Some((text, Act::NewBase(t, s)));
                self.site_why = None;
            }
            // The box beside the map tells it, and keeps telling it.
            Err(why) => self.site_why = Some(why),
        }
        true
    }

    /// Whether the mouse is over the new base's box, whose clicks are not the map's.
    pub(super) fn over_site_box(&self, ui: &Ui, mouse: Vec2) -> bool {
        self.placing && side_box::area(ui, "new_base").is_some_and(|r| contains(r, mouse))
    }

    /// Where a new base may be built: a disc round each base, or its and the probes' radar, cut off at the map's edge.
    pub(super) fn draw_reach(&self, def: &StrategyDef, at: &dyn Fn([f32; 2]) -> Vec2, s: f32, r: [f32; 4]) {
        if !self.placing || self.minimap {
            return;
        }
        let col = def.map.reach_colour;
        let col = Color::new(col[0], col[1], col[2], col[3]);
        for (centre, reach) in self.campaign.base_discs(def).unwrap_or_default() {
            let p = at(centre);
            let edge = |k: i32| {
                let q = p + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 96.0) * reach * s;
                clip_segment(p, q, r, self.map_round).map(|(_, q)| q)
            };
            for k in 0..96 {
                if let (Some(a), Some(b)) = (edge(k), edge(k + 1)) {
                    draw_triangle(p, a, b, col);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_the_originals_takes_its_value() {
        assert_eq!(with("%s has arrived", "Fleet 1"), "Fleet 1 has arrived");
        assert_eq!(with("Fleet #%d", "2"), "Fleet #2");
        assert_eq!(with("Cost: $%s", &money(1500.0)), "Cost: $1,500");
    }

    /// The words name whoever flies there, not always the rival; an unknown id is "the enemy".
    #[test]
    fn a_sighting_names_the_faction_that_flies_there() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        let rules = content.unwrap().rules;
        let words = &rules.strategy.as_ref().unwrap().words;
        let met = |id: &str| with(&with_foe(&words.in_range, &rules, id), "Squadron 1");
        assert_eq!(met("raiders"), "Squadron 1 has the Black Comet in its sights. Your orders?");
        assert_eq!(met("visitors"), "Squadron 1 has craft of unknown make in its sights. Your orders?");
        assert!(met("dominion").contains("the Dominion"));
        assert!(met("nobody").contains("the enemy"));
    }
}
