//! The boxes over the strategy screen that wait for the player: cards, battles, offers,
//! attacks, saving and notices. [`StrategyScreen::prompts`](super::StrategyScreen) asks each in
//! turn; a method returns `None` when its box is not up (`?` on the `Option` field).

use super::*;
use crate::app::pages::{Facts, Look, Page};
use crate::campaign::escalation::Ended;
use crate::campaign::story;
use crate::content::screens::UiAction;

/// The campaign's record in one line, for its ending.
fn record_of(c: &Campaign, def: &StrategyDef) -> String {
    format!(
        "{}  -  final score {:.0}  -  {} battles won  -  {} bases, {} craft",
        c.date(def),
        c.score,
        c.story.battles_won,
        c.bases.iter().filter(|b| b.ship.is_none()).count(),
        c.craft.len()
    )
}

/// What an ending's screen can show.
struct EndingFacts<'a> {
    campaign: &'a Campaign,
    def: &'a StrategyDef,
    ending: usize,
}

impl Facts for EndingFacts<'_> {
    fn look(&self, _: &UiAction) -> Look {
        Look { usable: true, on: false }
    }

    fn value(&self, name: &str) -> Option<String> {
        let c = self.campaign;
        Some(match name {
            "ending" => story::ending_text(c, self.def, self.ending),
            "record" => {
                format!("{}  -  score {:.0}  -  battles won {}", c.date(self.def), c.score, c.story.battles_won)
            }
            "date" => c.date(self.def).to_string(),
            "score" => format!("{:.0}", c.score),
            "battles_won" => c.story.battles_won.to_string(),
            "bases" => c.bases.iter().filter(|b| b.ship.is_none()).count().to_string(),
            "craft" => c.craft.len().to_string(),
            _ => return None,
        })
    }

    fn level(&self, _: &str) -> f32 {
        0.0
    }
}

impl StrategyScreen {
    /// The modal prompts (an interception, a convoy, a choice, an offer, the ending, a
    /// notice, a title card). `Some(next)` when one is up: it takes the frame's input.
    pub(super) fn prompts(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        if self.name_prompt(ctx, def, input) {
            return Some(Next::Stay);
        }
        if self.popup.is_some() {
            self.popup_list(ctx, def, input);
            return Some(Next::Stay);
        }
        if self.menu_open {
            self.object_menu(ctx, def, input);
            return Some(Next::Stay);
        }
        if let Some((mission, party, pending)) = self.departing.take() {
            if pending == PendingBattle::Story {
                return Some(self.fly_story(&ctx.content.rules, def, mission, party).unwrap_or(Next::Stay));
            }
            return Some(self.fly_defence(def, mission, party, pending).unwrap_or(Next::Stay));
        }
        // The first that is up takes the frame: the order here is their priority.
        self.card_prompt(ctx, input)
            .or_else(|| self.interception_prompt(ctx, def, input))
            .or_else(|| self.lost_box(ctx, def, input).map(|_| Next::Stay))
            .or_else(|| self.ending_screen(ctx, def, input))
            .or_else(|| self.choice_prompt(ctx, def, input))
            .or_else(|| self.offer_prompt(ctx, def, input))
            .or_else(|| self.attack_prompt(ctx, def, input))
            .or_else(|| self.save_prompt(ctx, input))
            .or_else(|| self.game_menu_prompt(ctx, input))
            .or_else(|| self.report_prompt(ctx, def, input))
            .or_else(|| self.notice_prompt(ctx, def, input))
    }

    /// The input for a question the story has just put up: nothing for the first half second,
    /// or the second click of a double click on the card before it would answer it unread.
    fn settled(&self, input: &Input) -> Input {
        match get_time() - self.told_at < 0.5 {
            true => Input { clicked: false, enter: false, escape: false, ..*input },
            false => *input,
        }
    }

    /// A card of the story, until it is dismissed (by its button or a key: a stray click must
    /// not take a chapter's title away).
    fn card_prompt(&mut self, ctx: &AppContext, input: &Input) -> Option<Next> {
        let (title, text) = self.card.clone()?;
        if ask(ctx, input, "card", &title, &text, &["Continue"]).is_some() {
            self.card = None;
        }
        Some(Next::Stay)
    }

    /// A contact in range: fly the battle, auto-resolve it or break off.
    fn interception_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let id = self.battle?;
        if self.campaign.is_ambush(id) {
            return self.ambush_prompt(ctx, def, input, id);
        }
        if let Some(next) = self.arrival_box(ctx, def, input, id) {
            return Some(next);
        }
        let name = self
            .campaign
            .contacts
            .iter()
            .find(|c| c.id == id)
            .map(|c| def.raids[c.raid].name.clone())
            .unwrap_or_default();
        let party = self.campaign.battle_party(def, id);
        let body = match self.campaign.siege_of(id) {
            Some((b, _)) => format!(
                "{name} is attacking {}. {} of your craft are there to defend it. Break off, and it strikes at once.",
                self.campaign.bases[b].name,
                party.len()
            ),
            None => format!(
            "{name} is in range. {} of your craft can engage. Fly the battle yourself, or break off and let it pass.",
            party.len()
        ),
        };
        match ask(ctx, input, "interception", "Interception", &body, &["Fly the battle", "Auto-resolve", "Break off"]) {
            Some(1) if self.campaign.must_fly(def, id) => self.say("This one has to be flown."),
            Some(1) => self.auto_resolve(ctx, def, id, &party),
            Some(0) => {
                self.battle = None;
                let mission = self.campaign.battle_mission(def, id);
                if let (Some(&k), Some(m)) = (party.first(), mission) {
                    return Some(self.fly(def, k, m, PendingBattle::Contact(id)));
                }
                self.say("No craft can reach it.");
            }
            Some(_) => {
                self.break_off(def, id);
            }
            None => {}
        }
        Some(Next::Stay)
    }

    /// An ambush: nobody was warned, and nobody is asked whether they would rather not.
    fn ambush_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input, id: u32) -> Option<Next> {
        let title = def.ambushes.as_ref().map_or("", |a| a.title.as_str());
        let body = self.campaign.ambush_text(def, id);
        // (Esc is no answer: a stray key must not settle a battle.)
        let quiet = Input { escape: false, ..*input };
        let party = self.campaign.battle_party(def, id);
        match ask(ctx, &quiet, "ambush", title, &body, &["Fly the battle", "Auto-resolve"]) {
            Some(0) => {
                self.battle = None;
                if let (Some(&k), Some(m)) = (party.first(), self.campaign.battle_mission(def, id)) {
                    return Some(self.fly(def, k, m, PendingBattle::Contact(id)));
                }
                self.break_off(def, id);
            }
            Some(_) => self.auto_resolve(ctx, def, id, &party),
            None => {}
        }
        Some(Next::Stay)
    }

    /// Settles the interception of contact `id` without the player flying it; `party` are
    /// the craft that can engage.
    pub(super) fn auto_resolve(&mut self, ctx: &AppContext, def: &StrategyDef, id: u32, party: &[usize]) {
        // Fought without the player: the odds from both sides' strength, the
        // mission's own outcome actions for the result.
        self.battle = None;
        let mission = self.campaign.battle_mission(def, id);
        let mission = mission.and_then(|id| ctx.content.rules.missions.iter().find(|m| m.id == id));
        // Each craft with what it carries: guns of its own are worth as much here as in a battle.
        let rules = &ctx.content.rules;
        let class = |id: &str| rules.ship_id(id).map(|id| rules.ship(id).clone());
        let craft = |&k: &usize| {
            let c = class(&def.hulls[self.campaign.craft[k].hull].id)?;
            Some(self.campaign.loadout(def, k).on(rules, &c))
        };
        let mut ours: Vec<_> = party.iter().filter_map(craft).collect();
        // The capital ships that would be there count too.
        let (attacked, escorts) = self.ships_there(def, PendingBattle::Contact(id));
        // So do the guns of the base that is attacked, even when no craft is there.
        let guns = attacked
            .iter()
            .flat_map(|s| &s.modules)
            .filter(|(_, _, m)| attacked.as_ref().is_some_and(|s| self.campaign.is_defence(def, s.base, *m)));
        ours.extend(guns.filter_map(|(_, id, _)| class(id)));
        if !ours.is_empty() {
            ours.extend(escorts.iter().filter_map(|s| class(&s.class)));
        }
        // The original's hourly simulation (`auto_resolve:`): fought in game
        // time, the result arrives as a notice.
        if def.auto_resolve.is_some() {
            match self.campaign.start_offscreen(def, &ctx.content.rules, id) {
                Ok(()) => self.banner = Some("Auto-resolve: the battle is under way".into()),
                Err(e) => {
                    self.campaign.battle_result(def, id, "retreat", &[], 0);
                    self.say(format!("{e}: broke off."));
                }
            }
            return;
        }
        // The battle that would have been flown now, with the same craft in it.
        let own = ours.first().map(|c| c.id.clone());
        let mut fits = self.campaign.fit_context(def, rules, own.as_deref(), self.stances(def));
        fits.lot = mission.map_or(0, |m| self.battle_seed(&m.id));
        // Raiders that have fought before are only what is left of them.
        let band = self.campaign.band_of(id).map(<[_]>::to_vec);
        let mission = mission.map(|m| {
            let m = m.pick(fits.lot);
            let m = band.map_or_else(|| m.clone(), |b| m.with_band(&b));
            crate::content::escalation::escalate(rules, &m.settled(fits.lot), &fits)
        });
        match (&mission, ours.is_empty()) {
            (Some(m), false) => {
                let p = crate::balance::win_chance(rules, m, &ours, &fits);
                let result = if self.campaign.roll() < p { "win" } else { "lose" };
                let actions: Vec<String> = m
                    .outcomes
                    .iter()
                    .find(|(r, _)| r == result)
                    .map(|(_, a)| a.iter().map(|x| x.display()).collect())
                    .unwrap_or_default();
                let kills = if result == "win" { crate::balance::hostile_count(rules, m, own.as_deref()) } else { 0 };
                self.campaign.met_contact(def, id);
                // It counts like a flown one: a victory that was certain was an easy one.
                let foes = self.campaign.contact(id).map(|c| def.raids[c.raid].faction.clone());
                let ended = match result {
                    "win" => Ended::Reckoned { odds: p },
                    _ => Ended::Badly,
                };
                self.campaign.battle_told(def, foes.as_slice(), ended);
                self.campaign.battle_result(def, id, result, &actions, kills);
                self.banner = Some(format!("Auto-resolved ({:.0}% odds): {}", p * 100.0, result.to_uppercase()));
            }
            _ => {
                self.campaign.battle_result(def, id, "retreat", &[], 0);
                self.say("No craft can engage: broke off.");
            }
        }
    }

    /// The campaign ends with ending `e`: its film, then its page.
    pub(super) fn reach_ending(&mut self, def: &StrategyDef, e: usize) {
        self.ending = Some(e);
        self.pending_video = def.story.endings[e].video.clone();
    }

    /// The ending screen, over everything, with the way out of the campaign: the screen the
    /// ending names, else the engine's own page.
    fn ending_screen(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let e = self.ending?;
        ctx.ui.focus.layer("ending");
        let next = match self.ending_page(ctx, def, input, e) {
            Some(next) => next,
            None => self.plain_ending(ctx, def, input, e),
        };
        if !matches!(next, Next::Stay) {
            let _ = self.save(ctx);
        }
        Some(next)
    }

    /// The ending on the pack's own screen; `None` when it names none.
    fn ending_page(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input, e: usize) -> Option<Next> {
        let id = def.story.endings[e].screen.as_deref()?;
        if self.end_page.as_ref().is_none_or(|p| p.id() != id) {
            self.end_page = Page::find(ctx, Some(id));
        }
        // Taken out while it is drawn: its facts borrow the campaign.
        let mut page = self.end_page.take()?;
        page.draw(ctx, &EndingFacts { campaign: &self.campaign, def, ending: e });
        // The keys start on the way out, so that Enter leaves.
        page.places().for_each(|(action, r)| ctx.ui.focus.spot_at(*r, *action == UiAction::Menu));
        let pressed = page.at(input.mouse).filter(|_| input.clicked).cloned();
        let next = match pressed {
            Some(UiAction::Title(item)) if item == "credits" => Next::Credits,
            Some(action) if page.scroll(&action) => Next::Stay,
            Some(_) => Next::Menu,
            // (Enter while no button is marked; on a mark it is a press of that button.)
            None if input.escape || input.enter => Next::Menu,
            None => Next::Stay,
        };
        self.end_page = Some(page);
        Some(next)
    }

    /// The engine's own ending page: the title and text over the whole window, the
    /// campaign's record, then the credits or the menu.
    fn plain_ending(&self, ctx: &AppContext, def: &StrategyDef, input: &Input, e: usize) -> Next {
        let ui = &ctx.ui;
        let end = &def.story.endings[e];
        let (w, h) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.85));
        let (pw, ph) = (w * 0.7, h * 0.7);
        let (px, py) = ((w - pw) * 0.5, (h - ph) * 0.5);
        ui.panel(px, py, pw, ph);
        let k = (h / 720.0).max(0.6);
        let title = if end.victory { "VICTORY" } else { "DEFEAT" };
        let ts = 56.0 * k;
        ui.text_in(
            title,
            px + (pw - ui.measure(title, ts)) * 0.5,
            py + 80.0 * k,
            ts,
            if end.victory { ui.colour("border") } else { ui.colour("accent") },
        );
        let size = 20.0 * k;
        let lines = widgets::wrap(&story::ending_text(&self.campaign, def, e), pw - 80.0 * k, &|s| ui.measure(s, size));
        for (i, l) in lines.iter().enumerate() {
            ui.text_in(l, px + 40.0 * k, py + 130.0 * k + i as f32 * size * 1.35, size, ui.colour("text"));
        }
        let record = record_of(&self.campaign, def);
        ui.text_in(&record, px + 40.0 * k, py + ph - 90.0 * k, 16.0 * k, ui.colour("dim"));
        let bh = 34.0 * k;
        let row = [px + pw - 40.0 * k - 2.0 * 200.0 * k - 12.0, py + ph - bh - 30.0 * k, 2.0 * 200.0 * k + 12.0, bh];
        match widgets::button_row(ui, input, row, &[("Credits", true), ("Main menu", true)], 200.0 * k, 12.0) {
            Some(0) => Next::Credits,
            Some(_) => Next::Menu,
            None if input.enter || input.escape => Next::Menu,
            None => Next::Stay,
        }
    }

    /// A decision a story event asks for.
    fn choice_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let ev = self.choice?;
        let input = &self.settled(input);
        let labels: Vec<&str> = def.story.events[ev].choices.iter().map(|c| c.text.as_str()).collect();
        // Number keys too: 1, 2, 3 …
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5];
        let typed = keys.iter().take(labels.len()).position(|k| is_key_pressed(*k));
        let no_keys = Input { enter: false, escape: false, ..*input };
        if let Some(k) = ask(ctx, &no_keys, "choice", "A decision", "Choose:", &labels).or(typed) {
            self.choice = None;
            let events = self.campaign.choose(def, ev, k);
            // A mission taken here is the chapter's; without one its name is done with.
            if !events.iter().any(|e| matches!(e, crate::campaign::Event::Mission { .. })) {
                self.card_title = None;
            }
            self.hear(def, events);
        }
        Some(Next::Stay)
    }

    /// A mission offered by the story: fly it or decline.
    fn offer_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let m = self.offer.clone()?;
        let input = &self.settled(input);
        let name = ctx.content.rules.missions.iter().find(|x| x.id == m).map(|x| x.name.clone()).unwrap_or(m.clone());
        // One that waits is flown from the current base, now or whenever the player likes.
        let waits = self.campaign.story.assignments.iter().position(|a| *a == m);
        let body = match waits {
            Some(_) => format!("{name}\n\nIt waits until you are ready: it is in the menu of your base's star."),
            None => name,
        };
        let no = if waits.is_some() { "Later" } else { "Decline" };
        let title = self.chapter.clone().unwrap_or_else(|| "Mission offered".into());
        match ask(ctx, input, "offer", &title, &body, &["Fly it", no]) {
            Some(0) => {
                self.offer = None;
                match (waits, self.ready_craft()) {
                    (Some(i), _) => self.act(def, Act::Assignment(i)),
                    (None, Some(k)) => {
                        let mut party = launch::ready(&self.campaign, def, self.campaign.craft[k].base);
                        party.retain(|&j| j != k);
                        party.insert(0, k);
                        self.departing = Some((m, party, PendingBattle::Story));
                    }
                    (None, None) => {
                        self.campaign.offer_flown(def, &m, "no craft");
                        if let Some(c) = self.chapter.take() {
                            self.campaign.chapter_flown(def, &c, &m, "no craft");
                        }
                        let waits = !self.campaign.story.retries.is_empty();
                        self.say(if waits {
                            "No craft is ready to fly it. The call comes again as soon as one is."
                        } else {
                            "No ready craft to fly it."
                        });
                    }
                }
            }
            Some(_) if waits.is_some() => (self.offer, self.chapter) = (None, None),
            Some(_) => {
                self.offer = None;
                // (Who has nobody to send has not refused.)
                let why = if self.ready_craft().is_some() { "declined" } else { "no craft" };
                self.campaign.offer_flown(def, &m, why);
                if let Some(c) = self.chapter.take() {
                    self.campaign.chapter_flown(def, &c, &m, why);
                }
                self.say("Declined.");
            }
            None => {}
        }
        Some(Next::Stay)
    }

    /// Something of the player's under attack. Silent while the craft for it are chosen: the
    /// attack still waits, and leaving the launch dialog brings its question back.
    fn attack_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        if self.defending() {
            return None;
        }
        self.convoy_prompt(ctx, def, input)
            .or_else(|| self.survey_prompt(ctx, def, input))
            .or_else(|| self.colony_prompt(ctx, def, input))
            .or_else(|| self.strike_prompt(ctx, def, input))
            .or_else(|| self.invitation_prompt(ctx, def, input))
    }

    /// Whether somebody's invitation waits for an answer. (Asked of the campaign, not
    /// remembered: a loaded game asks again.)
    pub(super) fn invited(&self) -> bool {
        self.flying.is_none() && self.campaign.story.raids.invitation.is_some()
    }

    /// An invitation to raid a corporation (`relations.invites`): to fly with them, or to refuse.
    fn invitation_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        if !self.invited() {
            return None;
        }
        let i = self.campaign.invite(def)?;
        // What either answer does, in the percent the player knows reputations by.
        let rules = &ctx.content.rules;
        let who = rules.faction_id(&i.faction).map_or(i.faction.as_str(), |f| rules.faction(f).name.as_str());
        let names = self.campaign.joint_names(def);
        let victim = names.iter().find(|(k, _)| k == "victim").map_or("", |(_, n)| n.as_str());
        let points = |standing: f32| format!("{:+.0}%", standing * 0.5);
        let body = format!(
            "{}\n\nIf you go, reputation: {who} {}, {victim} {}, everybody else {}. If you refuse: {who} {}.",
            self.campaign.invitation_text(def),
            points(i.accepted),
            points(i.victim),
            points(i.others),
            points(i.refused),
        );
        // (Esc is no answer: a stray key must not insult pirates.)
        let quiet = Input { escape: false, ..*input };
        match ask(ctx, &quiet, "invitation", &i.words.title, &body, &[&i.words.join, &i.words.refuse]) {
            Some(0) => {
                if !self.defend(def, PendingBattle::Joint) {
                    self.campaign.settle_invitation();
                    self.say("No ready craft: they go without you, and hold no grudge.");
                }
            }
            Some(_) => self.campaign.decline_raid(def),
            None => {}
        }
        Some(Next::Stay)
    }

    /// A supply convoy under attack.
    fn convoy_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let v = self.convoy?;
        let body = "A supply convoy is under attack. Fly its escort, or let it fight through on its own.";
        match ask(ctx, input, "convoy", "Convoy ambushed", body, &["Fly the escort", "Let it fight"]) {
            Some(0) => {
                if !self.defend(def, PendingBattle::Convoy(v)) {
                    self.convoy = None;
                    self.campaign.convoy_result(def, v, None);
                    self.say("No ready craft: the convoy fights through alone.");
                }
            }
            Some(_) => {
                self.convoy = None;
                self.campaign.convoy_result(def, v, None);
            }
            None => {}
        }
        Some(Next::Stay)
    }

    /// A colony ship under attack.
    fn colony_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let ship = self.colony?;
        let c = &self.campaign;
        let (name, to) =
            c.colonies.ships.get(ship).map(|x| (x.name.clone(), c.systems[x.system].name.clone())).unwrap_or_default();
        let body = format!(
            "The colony ship {name}, bound for {to}, is under attack. Fly to her defence, or leave the colonists to their luck."
        );
        match ask(ctx, input, "colony", "Colony ship attacked", &body, &["Fly to her defence", "Let it be"]) {
            Some(0) => {
                if !self.defend(def, PendingBattle::Colony(ship)) {
                    self.colony = None;
                    self.campaign.colony_result(def, ship, None);
                    self.say("No ready craft: the colony ship is on her own.");
                }
            }
            Some(_) => {
                self.colony = None;
                self.campaign.colony_result(def, ship, None);
            }
            None => {}
        }
        Some(Next::Stay)
    }

    /// A survey ship under attack.
    fn survey_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let sv = self.survey?;
        let at = self
            .campaign
            .logistics
            .surveys
            .get(sv)
            .map(|x| self.campaign.systems[x.system].name.clone())
            .unwrap_or_default();
        let body = format!("The survey ship at {at} is under attack. Fly its escort, or let it try to get away alone.");
        match ask(ctx, input, "survey", "Survey ship attacked", &body, &["Fly the escort", "Let it be"]) {
            Some(0) => {
                if !self.defend(def, PendingBattle::Survey(sv)) {
                    self.survey = None;
                    self.campaign.survey_result(def, sv, None);
                    self.say("No ready craft: the survey ship is on its own.");
                }
            }
            Some(_) => {
                self.survey = None;
                self.campaign.survey_result(def, sv, None);
            }
            None => {}
        }
        Some(Next::Stay)
    }

    /// A construction site under attack.
    fn strike_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let f = self.strike?;
        let what = def
            .logistics
            .as_ref()
            .zip(self.campaign.logistics.facilities.get(f))
            .map(|(l, fac)| {
                format!("{} at {}", l.facility_types[fac.ftype].name, self.campaign.systems[fac.system].name)
            })
            .unwrap_or_default();
        let body = format!("Enemy craft are striking the {what} under construction. Fly its defence, or let the strike set the work back.");
        match ask(ctx, input, "strike", "Construction under attack", &body, &["Fly the defence", "Let it be"]) {
            Some(0) => {
                let why = match self.defence_mission(def, PendingBattle::Strike(f)) {
                    None => "This campaign has no defence mission: the strike is settled without you.",
                    Some(_) => "No ready craft: the strike goes unopposed.",
                };
                if !self.defend(def, PendingBattle::Strike(f)) {
                    self.strike = None;
                    self.campaign.strike_result(def, f, None);
                    self.say(why);
                }
            }
            Some(_) => {
                self.strike = None;
                self.campaign.strike_result(def, f, None);
            }
            None => {}
        }
        Some(Next::Stay)
    }

    /// The notice of something that happened, with its buttons.
    fn notice_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let b = self.banner.clone()?;
        // A kind the skin has a box for waits its turn among the reports.
        if report::boxed(ctx, self.banner_kind) {
            self.box_notice(ctx, def, self.banner_kind, b);
            self.banner = None;
            self.banner_kind = NoticeKind::Other;
            return self.report_prompt(ctx, def, input);
        }
        if let Some(next) = self.alert_box(ctx, def, input) {
            return Some(next);
        }
        // `clock.notices: ask`: the original's two buttons — keep the speed, or drop
        // to the slowest (its "OK (5 secs)"). Captions may be text keys.
        let clock = &def.clock;
        let caption = |t: &str| ctx.content.text.resolve(t).unwrap_or_else(|k| k);
        // Only the kinds the campaign lists ask (the original: base and module built,
        // research complete, deliveries, reports, sightings, damage); the rest are a
        // plain OK that keeps the speed.
        let asks = clock.notices == NoticeClock::Ask && clock.asks(self.banner_kind);
        let labels: Vec<String> =
            if asks { clock.notice_buttons.iter().map(|t| caption(t)).collect() } else { vec!["OK".into()] };
        // Buttons that lead to a screen, on the campaign's own screens. (`~`: as wide as
        // the box, so each has a row of its own.)
        let kind = self.banner_kind;
        let own_screens = self.history.is_some() && !self.testbed;
        let links: Vec<_> = clock.notice_links.iter().filter(|l| l.0 == kind && own_screens).collect();
        let first_link = labels.len();
        let labels: Vec<String> =
            labels.into_iter().chain(links.iter().map(|l| format!("~{}", caption(&l.1)))).collect();
        let title = clock.notice_titles.iter().find(|t| t.0 == kind).map_or("Report".into(), |t| caption(&t.1));
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        if let Some(k) = ask(ctx, input, notice_name(kind), &title, &b, &refs) {
            self.banner = None;
            self.banner_kind = NoticeKind::Other;
            // Going to a screen also slows the clock, as in the original.
            let link = k.checked_sub(first_link).and_then(|n| links.get(n));
            if (asks && k == 1) || link.is_some() {
                self.speed = clock.on_event;
            }
            if let (Some((_, _, screen)), Some(h)) = (link, self.history.as_mut()) {
                h.push(screen);
            }
        }
        Some(Next::Stay)
    }
}
