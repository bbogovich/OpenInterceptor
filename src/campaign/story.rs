//! # The story in play: events, arcs, plans, relations, the strategist, endings (Stage 5)
//!
//! The runtime of [`crate::content::story`]. Each hour of campaign time, [`step`]:
//!
//! 1. checks the events whose period has come round (a day, a week, a month, or a battle
//!    or a finished topic since the last check): an event fires when its condition holds,
//!    its chance comes up, it is not spent (`once`) or cooling down, and — for an arc's
//!    step — it is the arc's next step;
//! 2. works on the rival's plans: once started, every so often a **shipment** leaves as a
//!    raid contact; one that reaches its destination adds a component (one the player
//!    destroys does not); warnings and completion run their actions;
//! 3. once a month, lets relations drift and moves the rival's aggression (raids are more
//!    likely while the player sits back, less while the player is winning);
//! 4. checks the victory and defeat conditions; the first that holds ends the campaign.
//!
//! Actions ([`Campaign::apply_actions`]) are the one place the story changes the
//! campaign: messages, flags, money, score, relations, research, offered missions,
//! raids, plan progress, aggression and endings. A `script(...)` action runs a Tier 2
//! script in the campaign context ([`CampaignHost`]); each action it takes is applied
//! at once, through the same `apply_actions`, so later lines of the script see it.

use super::{Campaign, Contact, Cx, Event, Message, NoticeKind};
use crate::content::story::Check;
use crate::content::strategy::StrategyDef;
use crate::script::action::Action;
use crate::script::stmt::Host;
use crate::script::{Context, Value};
use std::cell::Cell;

/// What a campaign script runs against: the campaign's queries and its actions.
///
/// The script both reads the campaign (queries take `&self`) and changes it (actions
/// take `&mut self`), never at the same time, so the host holds the one `&mut Campaign`
/// and lends it out shared for each query. The roll generator is kept in a `Cell` here
/// while the script runs (a query may roll `random`) and handed back to the campaign
/// around each action and at the end.
pub struct CampaignHost<'a> {
    /// The campaign the script reads and changes.
    pub c: &'a mut Campaign,
    /// Its definition (names, the story).
    pub def: &'a StrategyDef,
    /// Where actions report what the player should see.
    pub events: &'a mut Vec<Event>,
    /// The roll generator while the script runs.
    rng: Cell<u64>,
}

impl Context for CampaignHost<'_> {
    fn query(&self, id: u16, args: &[f32]) -> Value {
        let cx = Cx { c: self.c, def: self.def, base: None, system: None, rng: Cell::new(self.rng.get()) };
        let v = cx.query(id, args);
        self.rng.set(cx.rng.get());
        v
    }
}

impl Host for CampaignHost<'_> {
    fn act(&mut self, a: Action) {
        self.c.rng = self.rng.get();
        self.c.apply_actions(self.def, std::slice::from_ref(&a), self.events);
        self.rng.set(self.c.rng);
    }
}

/// A chapter whose mission was not won: it is offered once more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Retry {
    /// Index into `story.events`.
    pub event: usize,
    /// The hour it is offered again; `None`: it has been.
    pub at: Option<f64>,
    /// Which of the event's missions ([`StoryEventDef::missions`]) it was.
    pub mission: usize,
}

/// Hours until a mission that must be won comes round again, where its arc has no `retry`.
const REPLAY_AFTER: f32 = 72.0;

/// The story's state in a campaign.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoryState {
    /// Per event: times fired, and the hour it last fired.
    pub fired: Vec<u32>,
    pub last_fired: Vec<f64>,
    /// Per arc: steps done.
    pub arc_step: Vec<usize>,
    /// Per plan: started?, components done, the hour of the next shipment roll, warnings given.
    pub plan_started: Vec<bool>,
    pub plan_done: Vec<u32>,
    pub plan_next: Vec<f64>,
    pub plan_warned: Vec<usize>,
    /// Faction id → standing with the player.
    pub standing: Vec<(String, f32)>,
    /// The rival's aggression (multiplies raid chances).
    pub aggression: f32,
    pub battles_won: u32,
    /// Battles won since the last monthly review.
    pub month_wins: u32,
    /// A battle was fought / a topic finished since the last check (after_battle, on_research).
    pub battle_pending: bool,
    pub research_pending: bool,
    /// The ending reached (index into `story.endings`).
    pub ending: Option<usize>,
    /// Per event: the hour a delayed firing is due (`delay:`), if one is waiting.
    pub pending_at: Vec<Option<f64>>,
    /// The hour of the next side-mission check.
    pub side_next: f64,
    /// The aliens' economy (`strategist.economy`).
    pub alien: AlienState,
    /// Missions that wait for the player (`assignment(<mission>)`), until they are won.
    pub assignments: Vec<String>,
    /// Chapters whose mission was not won: the event, and the hour it is offered once more
    /// (`None`: that has been done).
    pub retries: Vec<Retry>,
    /// Chapters put to the player and not settled yet: the event, and the mission it offered
    /// (an index into its missions; `None`: its choice). The game is saved before a battle, so a
    /// chapter whose battle was never finished is known by this and is put again.
    pub open: Vec<(usize, Option<usize>)>,
    /// How the raids and events with `after:` stand; one that never came is not in it.
    pub offers: Vec<super::offers::OfferState>,
    /// The invitation to raid with somebody, and the raids flown together (`relations.invites`).
    pub raids: super::relations::Raids,
    /// How the last battles with each faction went (`escalation.<faction>.easy`).
    pub runs: Vec<super::escalation::Run>,
}

/// The aliens' money and tech level (RQ-S-14, strategy README §6.1).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AlienState {
    /// Unsplit money, and the funds a split fills: research budget, goods, Doomsday.
    pub treasury: f64,
    pub research_budget: f64,
    pub goods: f64,
    pub doomsday: f64,
    /// Research money spent so far (it raises the tech level).
    pub research: f64,
    /// Tech level 1 – 3.
    pub tech: u8,
    /// The hours of the next income, split and spending.
    pub next_income: f64,
    pub next_split: f64,
    pub next_spend: f64,
}

impl AlienState {
    /// The numbers in field order (saves).
    pub fn to_nums(&self) -> [f64; 10] {
        [
            self.treasury,
            self.research_budget,
            self.goods,
            self.doomsday,
            self.research,
            self.tech as f64,
            self.next_income,
            self.next_split,
            self.next_spend,
            0.0,
        ]
    }

    /// From [`to_nums`](Self::to_nums)' numbers (missing ones keep `base`'s).
    pub fn from_nums(v: &[f64], base: AlienState) -> AlienState {
        if v.len() < 9 {
            return base;
        }
        AlienState {
            treasury: v[0],
            research_budget: v[1],
            goods: v[2],
            doomsday: v[3],
            research: v[4],
            tech: v[5] as u8,
            next_income: v[6],
            next_split: v[7],
            next_spend: v[8],
        }
    }
}

impl StoryState {
    /// The story at the start of a campaign: nothing has fired yet.
    pub fn new(def: &StrategyDef) -> StoryState {
        let s = &def.story;
        StoryState {
            fired: vec![0; s.events.len()],
            last_fired: vec![f64::NEG_INFINITY; s.events.len()],
            arc_step: vec![0; s.arcs.len()],
            plan_started: vec![false; s.plans.len()],
            plan_done: vec![0; s.plans.len()],
            plan_next: vec![0.0; s.plans.len()],
            plan_warned: vec![0; s.plans.len()],
            standing: s.relations.as_ref().map(|r| r.start.clone()).unwrap_or_default(),
            aggression: s.strategist.start,
            pending_at: vec![None; s.events.len()],
            side_next: s.side_missions.as_ref().map_or(0.0, |m| m.first[0] as f64),
            alien: match &s.alien_economy {
                Some(e) => AlienState {
                    tech: 1,
                    next_income: e.income_every as f64,
                    next_split: e.split_every as f64,
                    next_spend: e.spend_every as f64,
                    ..Default::default()
                },
                None => AlienState { tech: 1, ..Default::default() },
            },
            ..Default::default()
        }
    }

    /// A faction's standing (0 when not listed).
    pub fn standing(&self, faction: &str) -> f32 {
        self.standing.iter().find(|(f, _)| f == faction).map(|(_, v)| *v).unwrap_or(0.0)
    }

    /// A plan's progress, 0..1.
    pub fn plan_progress(&self, def: &StrategyDef, plan: usize) -> f32 {
        (self.plan_done[plan] as f32 / def.story.plans[plan].total() as f32).min(1.0)
    }
}

impl Campaign {
    /// Whether raids of `faction` may fly: with dynamic relations, only while it is
    /// hostile (a bribed or befriended faction stops raiding), or when it never stops
    /// ([`Campaign::raid_share`] then says how often).
    pub fn raids_allowed(&self, def: &StrategyDef, faction: &str) -> bool {
        self.raid_share(def, faction, false) > 0.0
    }

    /// Whether `faction` is still a secret (`veiled:`).
    pub fn veiled(&self, def: &StrategyDef, faction: &str) -> bool {
        def.veil.as_ref().is_some_and(|v| v.faction == faction && !self.flags.contains(&v.until))
    }

    /// The actions of the choice a `one_of(…)` falls on, by this campaign's next lot.
    pub(super) fn drawn(&mut self, arg: &str) -> Vec<String> {
        let all = crate::script::action::choices(arg).unwrap_or_default();
        let roll = self.roll();
        crate::script::action::draw(&all, roll).map(|c| c.actions.clone()).unwrap_or_default()
    }

    /// `page(<id>)`: opens a page of the archive, whatever its `unlock:` says.
    fn give_page(&mut self, def: &StrategyDef, id: &str, events: &mut Vec<Event>) {
        let Some(entry) = def.story.encyclopaedia.iter().find(|e| e.id == id) else { return };
        let flag = format!("page.{id}");
        if self.flags.contains(&flag) {
            return;
        }
        self.flags.push(flag);
        let text = format!("New in the Archive: {}", entry.title);
        self.log(text.clone());
        events.push(Event::Notice(text, NoticeKind::Other));
    }

    /// `craft(<hull>)`: a craft joins base `base`, or the first base with room in its hangar.
    pub(super) fn give_craft(&mut self, def: &StrategyDef, base: usize, id: &str) {
        let Some(hull) = def.hull(id) else { return };
        let room = |b: &usize| (self.craft.iter().filter(|c| c.base == *b).count() as u32) < self.hangar(def, *b);
        let free = std::iter::once(base).filter(|b| *b < self.bases.len()).chain(0..self.bases.len()).find(room);
        let name = &def.hulls[hull].name;
        let text = match free {
            Some(b) => {
                self.add_craft(def, hull, b);
                format!("{}: a {name} has joined", self.bases[b].name)
            }
            None => format!("No hangar has room: the {name} is not delivered"),
        };
        self.log(text);
    }

    /// Applies a list of story actions.
    pub fn apply_actions(&mut self, def: &StrategyDef, actions: &[Action], events: &mut Vec<Event>) {
        for a in actions {
            if let Some(program) = &a.program {
                let rng = Cell::new(self.rng);
                let mut host = CampaignHost { c: self, def, events, rng };
                let stopped = program.run(&mut host).is_err();
                let rng = host.rng.get();
                self.rng = rng;
                if stopped {
                    self.log(format!("Script stopped: {} used its whole operation budget", program.reference()));
                }
                continue;
            }
            let arg = |i: usize| a.args.get(i).map(String::as_str).unwrap_or("");
            let num = |i: usize| arg(i).trim_start_matches('+').parse::<f32>().unwrap_or(0.0);
            match a.name {
                name @ ("message" | "transmission") => {
                    let t = arg(0).to_string();
                    self.log(t.clone());
                    let kind = if name == "message" { NoticeKind::Other } else { NoticeKind::Transmission };
                    events.push(Event::Notice(t, kind));
                }
                "news" => self.log(format!("News: {}", arg(0))),
                "video" => events.push(Event::Video { reference: arg(0).to_string() }),
                "play_cutscene" => events.push(Event::Cutscene { id: arg(0).to_string() }),
                "card" => {
                    let (title, text) = arg(0).split_once('|').unwrap_or((arg(0), ""));
                    self.log(title.trim().to_string());
                    events.push(Event::Card { title: title.trim().to_string(), text: text.trim().to_string() });
                }
                "set_flag" => {
                    if !self.flags.iter().any(|f| f == arg(0)) {
                        self.flags.push(arg(0).to_string());
                    }
                }
                "clear_flag" => self.flags.retain(|f| f != arg(0)),
                "money" => self.money += num(0) as f64,
                "score" => self.credit_score(def.score(arg(0)) as f64, None),
                "relation" => self.change_standing(def, arg(0), num(1), events),
                "one_of" => {
                    // The lot is the campaign's own, so a saved game draws the same.
                    let drawn = self.drawn(arg(0));
                    let parsed: Vec<Action> = drawn
                        .iter()
                        .filter_map(|a| crate::script::action::parse(a, crate::script::action::EVENT_ACTIONS).ok())
                        .collect();
                    self.apply_actions(def, &parsed, events);
                }
                "page" => self.give_page(def, arg(0), events),
                "craft" => self.give_craft(def, 0, arg(0)),
                "research" => {
                    if let Some(t) = def.topic(arg(0)) {
                        self.learn(t);
                    }
                }
                // A hidden topic is discovered (kept as the flag `discovered.<topic>`).
                "discover" => {
                    if def.topic(arg(0)).is_none() {
                        self.log(format!("discover: no research topic '{}'", arg(0)));
                        continue;
                    }
                    let flag = format!("discovered.{}", arg(0));
                    if !self.flags.contains(&flag) {
                        self.flags.push(flag);
                        if let Some(t) = def.topic(arg(0)) {
                            let text = format!("New research possible: {}", def.research[t].name);
                            self.log(text.clone());
                            events.push(Event::Notice(text, NoticeKind::Other));
                        }
                    }
                }
                "intel" => self.draw_intel(def, arg(0), events),
                "advance" => self.advance_topic(def, arg(0), num(1), events),
                "finish_research" => self.finish_research(def, events),
                "wreck" => self.wreck_sites(def, arg(0)),
                "reveal" => self.reveal_system(arg(0), events),
                "track" => self.track_raid(def, arg(0), events),
                "recover" => self.recover_named(def, 0, &format!("{}, {}", arg(0), num(1))),
                "mission" => {
                    self.alarmed();
                    events.push(Event::Mission { mission: arg(0).to_string() });
                }
                "assignment" => {
                    self.alarmed();
                    let mission = arg(0).to_string();
                    if !self.story.assignments.contains(&mission) {
                        self.story.assignments.push(mission.clone());
                    }
                    events.push(Event::Mission { mission });
                }
                "deliver" => {
                    if let Some(t) = def.base_type(arg(0)) {
                        self.deliver_ship(def, t);
                    }
                }
                "raid" => {
                    if let Some(r) = def.raids.iter().position(|x| x.id == arg(0)) {
                        if !self.bases.is_empty() {
                            self.launch(def, r);
                        }
                    }
                }
                "plan" => {
                    if let Some(p) = def.story.plan(arg(0)) {
                        self.add_plan_progress(def, p, num(1).max(0.0) as u32, events);
                    }
                }
                "aggression" => {
                    let s = def.story.strategist;
                    self.story.aggression =
                        (self.story.aggression + num(0)).clamp(s.min.min(s.start), s.max.max(s.start));
                }
                "victory" | "defeat" => {
                    if let (None, Some(e)) = (self.story.ending, def.story.ending(arg(0))) {
                        self.story.ending = Some(e);
                        events.push(Event::Ending { ending: e });
                    }
                }
                _ => {}
            }
        }
    }

    /// Changes a faction's standing; announces a change of stance.
    pub(crate) fn change_standing(&mut self, def: &StrategyDef, faction: &str, by: f32, events: &mut Vec<Event>) {
        let Some(r) = def.story.relations.as_ref().filter(|r| r.dynamic) else { return };
        if r.own.as_deref() == Some(faction) {
            return;
        }
        let before = self.story.standing(faction);
        let after = (before + by).clamp(-100.0, 100.0);
        match self.story.standing.iter_mut().find(|(f, _)| f == faction) {
            Some((_, v)) => *v = after,
            None => self.story.standing.push((faction.to_string(), after)),
        }
        let (old, new) = (r.stance(before).to_string(), r.stance(after).to_string());
        if old != new {
            // A corporation is known by its name.
            let corps = def.logistics.iter().flat_map(|l| &l.corporations);
            let t = match corps.into_iter().find(|c| c.id == faction) {
                Some(c) => format!("Relations: {} is now {new} (was {old})", c.name),
                None => format!("Relations: {faction} are now {new} (were {old})"),
            };
            self.log(t.clone());
            events.push(Event::Notice(t, NoticeKind::Other));
        }
    }

    /// Components added to a plan: warnings as it passes them, completion at the end.
    fn add_plan_progress(&mut self, def: &StrategyDef, plan: usize, n: u32, events: &mut Vec<Event>) {
        let p = &def.story.plans[plan];
        let total = p.total();
        if self.story.plan_done[plan] >= total {
            return;
        }
        // A stage held at half (`half_until`): the piece is wasted, and made again.
        if let Some((k, before)) = p.stage_of(self.story.plan_done[plan]) {
            let s = &p.stages[k];
            if s.half_until.is_some() && before >= s.count / 2 && !self.holds(def, s.half_until.as_ref()) {
                return;
            }
        }
        self.story.plan_done[plan] = (self.story.plan_done[plan] + n).min(total);
        let progress = self.story.plan_progress(def, plan);
        while self.story.plan_warned[plan] < p.warnings.len() && progress >= p.warnings[self.story.plan_warned[plan]].0
        {
            let actions = p.warnings[self.story.plan_warned[plan]].1.clone();
            self.story.plan_warned[plan] += 1;
            self.apply_actions(def, &actions, events);
        }
        if self.story.plan_done[plan] >= total {
            let actions = p.complete.clone();
            self.apply_actions(def, &actions, events);
        }
    }

    /// A shipment of a plan reached its destination.
    pub(crate) fn shipment_arrived(&mut self, def: &StrategyDef, contact: &Contact, events: &mut Vec<Event>) {
        if let Some(p) = contact.plan {
            let name = def.story.plans[p].id.clone();
            self.log(format!("A shipment for the rival's {name} got through"));
            self.add_plan_progress(def, p, 1, events);
        }
    }

    /// The player won a battle (called from `battle_result`).
    pub(crate) fn battle_won(&mut self) {
        self.story.battles_won += 1;
        self.story.month_wins += 1;
    }

    /// A story mission (offered by an event) has been flown: its outcome's campaign
    /// actions apply, and a win counts.
    pub fn mission_result(&mut self, def: &StrategyDef, result: &str, actions: &[String], kills: u32) {
        // No contact is involved: `battle_result` with an id no contact has applies the
        // outcome's actions (score, money, flags, salvage) and the win.
        self.battle_result(def, u32::MAX - 1, result, actions, kills);
    }

    /// Writes in the log how a chapter's mission ended. Where its arc says so (`retry`), one that
    /// was lost, left or declined is offered a second time, but not a third. One that nobody was
    /// there to fly has not been offered at all yet: it waits for a craft, whatever `replayable`
    /// says, or a chapter would be missed because the squadron was out on patrol.
    pub fn chapter_flown(&mut self, def: &StrategyDef, chapter: &str, mission: &str, result: &str) {
        let how = match result {
            "win" => "won",
            "draw" => "undecided",
            "retreat" => "you left the battle",
            "declined" => "declined",
            "no craft" => "no craft was ready to fly it",
            _ => "lost",
        };
        self.log(format!("{chapter}: {how}"));
        // (With a choice of missions, the one that was taken comes round again, not another. The
        // title alone does not tell: chapters of two mods may be called the same.)
        let named =
            |e: &crate::content::story::EventDef| e.card_title() == Some(chapter) && e.missions().any(|m| m == mission);
        let Some(e) = def.story.events.iter().position(named) else { return };
        let ev = &def.story.events[e];
        let Some(m) = ev.missions().position(|m| m == mission) else { return };
        self.story.open.retain(|o| o.0 != e);
        let retry = def.story.retry(ev);
        if result == "no craft" && retry.is_some() {
            self.wait_for_craft(e, m, chapter);
            return;
        }
        self.settle(def, e);
        match (ev.replayable, result) {
            (Some(true), "win") => {
                self.story.retries.retain(|r| r.event != e);
                return;
            }
            // Until it is won.
            (Some(true), _) => {
                let at = Some(self.hours + retry.unwrap_or(REPLAY_AFTER) as f64);
                self.story.retries.retain(|r| r.event != e);
                self.story.retries.push(Retry { event: e, at, mission: m });
                self.log(format!("{chapter}: it is not over, and will come round again"));
                return;
            }
            (Some(false), _) | (None, "win" | "draw") => return,
            _ => {}
        }
        let Some(hours) = retry else { return };
        if self.story.retries.iter().all(|r| r.event != e) {
            self.story.retries.push(Retry { event: e, at: Some(self.hours + hours as f64), mission: m });
            self.log(format!("{chapter}: it will be offered once more"));
        }
    }

    /// Event `e`'s mission is over, however it went: what its `settled:` says happens now.
    pub(super) fn settle(&mut self, def: &StrategyDef, e: usize) {
        let mut events = Vec::new();
        self.apply_actions(def, &def.story.events[e].settled, &mut events);
        self.name_lost_gate(def);
        // (No clock is running here to hand the events to: the screen shows `notices`.)
        self.notices.extend(events.into_iter().filter_map(|e| match e {
            Event::Notice(text, _) => Some(text),
            _ => None,
        }));
    }

    /// Puts mission number `m` of event `e` aside until somebody can fly it.
    fn wait_for_craft(&mut self, e: usize, m: usize, chapter: &str) {
        self.story.retries.retain(|r| r.event != e);
        self.story.retries.push(Retry { event: e, at: Some(self.hours), mission: m });
        self.log(format!("{chapter}: it waits until a craft is ready"));
    }

    /// A save from before chapters waited for a craft (app 0.22.137): those that were missed for
    /// want of one, and of which nothing was heard since, come round after all.
    pub(super) fn restore_missed(&mut self, def: &StrategyDef) {
        for (e, ev) in def.story.events.iter().enumerate() {
            let Some(title) = ev.card_title().filter(|_| ev.arc.is_some() && def.story.retry(ev).is_some()) else {
                continue;
            };
            let start = format!("{title}: ");
            let last = self.messages.iter().rev().find_map(|m| m.text.strip_prefix(start.as_str()));
            let missed = last == Some("no craft was ready to fly it") && ev.missions().next().is_some();
            if missed && self.story.retries.iter().all(|r| r.event != e || r.at.is_none()) {
                self.wait_for_craft(e, 0, title);
            }
        }
    }

    /// The first craft at home with a pilot who is fit to fly.
    pub fn ready_craft(&self) -> Option<usize> {
        let piloted = |k| self.pilots.iter().any(|p| p.craft == Some(k) && p.state == super::PilotState::Ready);
        (0..self.craft.len()).find(|&k| self.craft[k].away.is_none() && !self.craft[k].adrift && piloted(k))
    }

    /// The waiting mission `mission` has been flown; won, it waits no more.
    pub fn assignment_flown(&mut self, mission: &str, result: &str) {
        if result == "win" {
            self.story.assignments.retain(|m| m != mission);
        }
    }

    /// Fires event `e` now, whatever its condition (the testbed's event debugger): its
    /// arc advances if this is the arc's next step, its actions run, its choice is
    /// offered.
    pub fn fire_event(&mut self, def: &StrategyDef, e: usize) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(ev) = def.story.events.get(e) else { return events };
        self.story.fired[e] += 1;
        self.story.last_fired[e] = self.hours;
        if let Some(a) = ev.arc {
            if def.story.arcs[a].steps.get(self.story.arc_step[a]) == Some(&e) {
                self.story.arc_step[a] += 1;
            }
        }
        self.log(format!("Debug: fired event {}", ev.id));
        let actions = ev.actions.clone();
        self.apply_actions(def, &actions, &mut events);
        if !ev.choices.is_empty() {
            events.push(Event::Choice { event: e });
        }
        events
    }

    /// The player chose option `choice` of event `event`.
    pub fn choose(&mut self, def: &StrategyDef, event: usize, choice: usize) -> Vec<Event> {
        let mut events = Vec::new();
        if let Some(c) = def.story.events.get(event).and_then(|e| e.choices.get(choice)) {
            let actions = c.actions.clone();
            self.log(format!("Chose: {}", c.text));
            self.apply_actions(def, &actions, &mut events);
            // Settled, unless the choice was a mission: that is still to be flown.
            if self.story.open.iter().any(|o| o.0 == event) {
                self.story.open.retain(|o| o.0 != event);
                let mission = actions.iter().find(|a| a.name == "mission").and_then(|a| a.args.first());
                let nth = mission.and_then(|m| def.story.events[event].missions().position(|x| x == m));
                if nth.is_some() {
                    self.story.put(event, nth);
                }
            }
        }
        events
    }

    /// Whether the battle with contact `id` can only be flown (`raids.<id>.must_fly`).
    pub fn must_fly(&self, def: &StrategyDef, id: u32) -> bool {
        self.contacts.iter().any(|x| x.id == id && def.raids[x.raid].must_fly)
    }

    /// What a loaded campaign has to put to the player again: the chapters whose battle or choice
    /// was never finished, each with its card.
    pub fn unsettled(&self, def: &StrategyDef) -> Vec<Event> {
        let mut out = Vec::new();
        for &(e, mission) in &self.story.open {
            let Some(ev) = def.story.events.get(e) else { continue };
            let mission = match mission {
                Some(k) => match ev.missions().nth(k) {
                    Some(m) => Some(Event::Mission { mission: m.to_string() }),
                    None => continue,
                },
                None => None,
            };
            let card = ev.actions.iter().find(|a| a.name == "card").and_then(|a| a.args.first());
            if let Some(card) = card {
                let (title, text) = card.split_once('|').unwrap_or((card.as_str(), ""));
                out.push(Event::Card { title: title.trim().to_string(), text: text.trim().to_string() });
            }
            out.push(mission.unwrap_or(Event::Choice { event: e }));
        }
        out.extend(self.unanswered(def));
        out
    }

    /// The encyclopaedia entries unlocked now: `(title, text)`.
    pub fn encyclopaedia(&mut self, def: &StrategyDef) -> Vec<(String, String)> {
        self.open_entries(def)
            .into_iter()
            .map(|k| (def.story.encyclopaedia[k].title.clone(), def.story.encyclopaedia[k].text.clone()))
            .collect()
    }

    /// The same as indices into `def.story.encyclopaedia`.
    pub fn open_entries(&mut self, def: &StrategyDef) -> Vec<usize> {
        (0..def.story.encyclopaedia.len())
            .filter(|&k| {
                let entry = &def.story.encyclopaedia[k];
                // A page that was handed out is open; one kept for that waits for it.
                self.flags.iter().any(|f| f.strip_prefix("page.") == Some(entry.id.as_str()))
                    || !entry.given
                        && self.met(entry)
                        && self.holds(def, entry.unlock.as_ref())
                        && !(entry.until.is_some() && self.holds(def, entry.until.as_ref()))
            })
            .collect()
    }
}

/// Fires event `e`: counts it, steps its arc, runs its actions and offers its choices.
pub(super) fn fire(c: &mut Campaign, def: &StrategyDef, e: usize, events: &mut Vec<Event>) {
    let ev = &def.story.events[e];
    c.story.fired[e] += 1;
    c.story.last_fired[e] = c.hours;
    if let Some(a) = ev.arc {
        // (One a flight brought on may come out of its turn: then the arc stays where it is.)
        if s_step(c, def, a) == Some(e) {
            c.story.arc_step[a] += 1;
        }
    }
    let actions = ev.actions.clone();
    c.apply_actions(def, &actions, events);
    c.event_offered(ev);
    // (Only chapters: `chapter_flown` and `choose` tell when they are settled.)
    if ev.arc.is_some() && ev.card_title().is_some() {
        if !ev.choices.is_empty() {
            c.story.put(e, None);
        } else if actions.iter().any(|a| a.name == "mission") {
            c.story.put(e, Some(0));
        }
    }
    if !ev.choices.is_empty() {
        events.push(Event::Choice { event: e });
    }
}

/// The aliens' treasury (README §6.1): income every `income_every` hours, a split every
/// `split_every` into research, goods and Doomsday funds, research spending every
/// `spend_every` (up to `research_per_downlink` × downlinks / 7, or / 14 with none), and the
/// tech level rising at the difficulty's thresholds.
fn alien_economy(c: &mut Campaign, def: &StrategyDef, now: f64) {
    let Some(e) = &def.story.alien_economy else { return };
    while now >= c.story.alien.next_income {
        c.story.alien.next_income += e.income_every as f64;
        // With the rival's outposts on the map (`alien_bases.outpost_income`) they pay;
        // else the economy's own formula (the original's fallback with one outpost or none).
        let income = match super::aliens::outpost_income(c, def) {
            Some(v) => v,
            None => c.eval(def, &e.income, None) as f64,
        };
        c.story.alien.treasury += income.max(0.0);
    }
    while now >= c.story.alien.next_split {
        c.story.alien.next_split += e.split_every as f64;
        let t = std::mem::take(&mut c.story.alien.treasury);
        let [r, g, d] = e.ratios;
        let sum = (r + g + d).max(1e-6) as f64;
        c.story.alien.research_budget += t * r as f64 / sum;
        c.story.alien.goods += t * g as f64 / sum;
        c.story.alien.doomsday += t * d as f64 / sum;
    }
    while now >= c.story.alien.next_spend {
        c.story.alien.next_spend += e.spend_every as f64;
        let cap =
            e.research_per_downlink as f64 * if e.downlinks > 0.0 { e.downlinks as f64 / 7.0 } else { 1.0 / 14.0 };
        let spend = c.story.alien.research_budget.min(cap);
        c.story.alien.research_budget -= spend;
        c.story.alien.research += spend;
        let levels = e.tech_levels.get(c.difficulty).or(e.tech_levels.last()).copied();
        if let Some([to2, to3]) = levels {
            let r = c.story.alien.research as f32;
            c.story.alien.tech = if r >= to3 {
                3
            } else if r >= to2 {
                2
            } else {
                1
            };
        }
    }
}

impl StoryState {
    /// Notes that chapter `e` waits for the player's answer: a mission of its, or its choice.
    fn put(&mut self, e: usize, mission: Option<usize>) {
        self.open.retain(|o| o.0 != e);
        self.open.push((e, mission));
    }
}

/// The event that is the next step of arc `a`.
fn s_step(c: &Campaign, def: &StrategyDef, a: usize) -> Option<usize> {
    def.story.arcs[a].steps.get(c.story.arc_step[a]).copied()
}

/// One slice of story time (`dt` hours that ended at `c.hours`).
pub fn step(c: &mut Campaign, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
    let s = &def.story;
    if c.story.ending.is_some() {
        return;
    }
    let (now, before) = (c.hours, c.hours - dt);
    // An arc does not wait for a step that is spent: one that came out of its turn, or that an
    // older save had behind a chapter added since.
    for (a, arc) in s.arcs.iter().enumerate() {
        let spent = |e: &usize| s.events[*e].once && c.story.fired[*e] > 0;
        while arc.steps.get(c.story.arc_step[a]).is_some_and(spent) {
            c.story.arc_step[a] += 1;
        }
    }
    let crossed = |period: f64| (now / period).floor() > (before / period).floor();
    let due = |k: Check, c: &Campaign| match k {
        Check::Daily => crossed(24.0),
        Check::Weekly => crossed(168.0),
        Check::Monthly => crossed(720.0),
        Check::AfterBattle => c.story.battle_pending,
        Check::OnResearch => c.story.research_pending,
        Check::Scheduled => false,
    };
    // 1. Events.
    for e in 0..s.events.len() {
        let ev = &s.events[e];
        // A delayed firing waits for its hour (RQ-S-15), whatever the event's check.
        if let Some(at) = c.story.pending_at[e] {
            if ev.every.is_some() && !c.holds(def, ev.when.as_ref()) {
                c.story.pending_at[e] = None; // it waited too long for its moment
            } else if now >= at && (ev.every.is_none() || c.good_moment(def, ev, events)) {
                c.story.pending_at[e] = None;
                fire(c, def, e, events);
            }
            continue;
        }
        // Its last date has come: as good as due, and certain.
        let overdue = ev.latest.is_some()
            && due(Check::Daily, c)
            && !(ev.once && c.story.fired[e] > 0)
            && c.holds(def, ev.latest.as_ref());
        let time = ev.every.map_or_else(|| due(ev.check, c), |h| crossed(h as f64));
        if !(time || overdue)
            || (ev.once && ev.after.is_none() && c.story.fired[e] > 0)
            || !c.may_come(&ev.id, ev.after.as_ref())
            || now - c.story.last_fired[e] < ev.cooldown as f64
        {
            continue;
        }
        if let Some(a) = ev.arc {
            let (arc, step) = (&s.arcs[a], c.story.arc_step[a]);
            if arc.steps.get(step) != Some(&e) {
                continue;
            }
            // Two chapters whose conditions hold at once must not follow on each other's heels.
            // (Any before it: a step added since the save was made may be older than those after it.)
            let done = &arc.steps[..step];
            if done.iter().any(|&k| now - c.story.last_fired[k] < arc.gap as f64) {
                continue;
            }
            // One that must be won holds up all that follows it.
            let unwon =
                |&e: &usize| s.events[e].replayable == Some(true) && c.story.retries.iter().any(|r| r.event == e);
            if done.iter().any(unwon) {
                continue;
            }
        }
        if !overdue && (!c.holds(def, ev.when.as_ref()) || c.roll() >= ev.chance) {
            continue;
        }
        match ev.delay {
            Some([lo, hi]) => c.story.pending_at[e] = Some(now + (lo + c.roll() * (hi - lo)) as f64),
            // (With a clock of its own it waits for a good moment, from the next hour on if not now.)
            None if ev.every.is_some() && !c.good_moment(def, ev, events) => c.story.pending_at[e] = Some(now),
            None => fire(c, def, e, events),
        }
    }
    // 1a. Chapters that were not won come round once more: the card and the mission, not what
    // else the event did.
    for k in 0..c.story.retries.len() {
        let r = c.story.retries[k];
        // (With everybody away there is nobody to offer it to: it waits.)
        if r.at.is_none_or(|at| at > now) || c.ready_craft().is_none() {
            continue;
        }
        let ev = &s.events[r.event];
        // (One that must be won is offered again and again, until its result takes it off the list.)
        let again = now + s.retry(ev).unwrap_or(REPLAY_AFTER) as f64;
        c.story.retries[k].at = (ev.replayable == Some(true)).then_some(again);
        if let (Some(title), Some(mission)) = (ev.card_title(), ev.missions().nth(r.mission)) {
            c.story.put(r.event, Some(r.mission));
            let text = def.words.second_call.clone();
            c.log(format!("{title}: offered once more"));
            events.push(Event::Card { title: title.to_string(), text });
            events.push(Event::Mission { mission: mission.to_string() });
            c.alarmed();
        }
    }
    // 1b. The side-mission scheduler (RQ-S-13): every few days the first entry of its list
    // whose months, event condition and chance pass fires.
    if let Some(sm) = &s.side_missions {
        // (In quiet times it waits: the first check after them comes at once.)
        // (The first date is rolled when its earliest hour has come.)
        let [soonest, latest] = sm.first;
        if latest > soonest && c.story.side_next == soonest as f64 && now >= c.story.side_next {
            c.story.side_next += (0.001 + c.roll() * (latest - soonest)) as f64;
        }
        if now >= c.story.side_next && !c.calm(def) {
            let [lo, hi] = sm.every;
            c.story.side_next = now + (lo + c.roll() * (hi - lo)) as f64;
            let month = c.month_index(def, now) as f32;
            for m in &sm.list {
                let ev = &s.events[m.event];
                if month < m.months[0] || month > m.months[1] || (ev.once && c.story.fired[m.event] > 0) {
                    continue;
                }
                if c.holds(def, ev.when.as_ref()) && c.roll() < m.chance {
                    fire(c, def, m.event, events);
                    break;
                }
            }
        }
    }
    // 1c. The aliens' economy (RQ-S-14).
    alien_economy(c, def, now);
    c.story.battle_pending = false;
    c.story.research_pending = false;
    // 2. Rival plans.
    for p in 0..s.plans.len() {
        let plan = &s.plans[p];
        if c.veiled(def, &plan.owner) {
            continue;
        }
        if !c.story.plan_started[p] {
            if c.holds(def, plan.start_when.as_ref()) {
                c.story.plan_started[p] = true;
                c.story.plan_next[p] = now + plan.every as f64;
                c.log(format!("Intelligence: the rival's {} has begun", plan.id));
            }
            continue;
        }
        // Pieces built by the rival's outposts (`work`), else rolled for (`every`, `chance`).
        if super::aliens::plan_work(def, p) {
            continue;
        }
        if c.story.plan_done[p] >= plan.total() || now < c.story.plan_next[p] {
            continue;
        }
        c.story.plan_next[p] = now + plan.every as f64;
        let Some(r) = plan.raid else { continue };
        if c.bases.is_empty() || c.roll() >= plan.chance {
            continue;
        }
        c.launch(def, r);
        if let Some(k) = c.contacts.last_mut() {
            k.plan = Some(p);
        }
    }
    // 3. The month: relations drift; the rival's mood.
    if crossed(720.0) {
        c.drift_standings(def);
        let st = s.strategist;
        c.story.aggression = if c.story.month_wins >= st.calm_after_wins && st.calm_after_wins > 0 {
            (c.story.aggression - st.down).max(st.min)
        } else {
            (c.story.aggression + st.up).min(st.max)
        };
        c.story.month_wins = 0;
    }
    // 4. Victory and defeat: every day, and at once when the last base has fallen.
    if crossed(24.0) || c.bases.is_empty() || events.iter().any(|e| matches!(e, Event::Ending { .. })) {
        check_end(c, def, events);
    }
}

/// The text of ending `e`, its `%s` (an original text) or `{system}` filled in: the black
/// hole the rival's plan was after, which is a hidden system; without one, the frontier.
pub fn ending_text(c: &Campaign, def: &StrategyDef, e: usize) -> String {
    let text = &def.story.endings[e].text;
    let gate = c.systems.iter().find(|s| s.class == "black_hole");
    let name = gate.map_or("frontier", |s| s.name.as_str());
    text.replace("{system}", name).replace("%s", name)
}

/// Checks the campaign's victory and defeat conditions (defeats first).
pub fn check_end(c: &mut Campaign, def: &StrategyDef, events: &mut Vec<Event>) {
    if c.story.ending.is_some() {
        return;
    }
    let s = &def.story;
    for (cond, ending) in s.defeat.iter().chain(&s.victory) {
        if c.holds(def, Some(cond)) {
            c.story.ending = Some(*ending);
            let t = ending_text(c, def, *ending);
            c.messages.push(Message { hour: c.hours, text: t, kind: Default::default() });
            events.push(Event::Ending { ending: *ending });
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::Event;
    use crate::content::strategy::tests::{build, SAMPLE};

    /// The strategy sample plus a story: a two-step arc, a choice, a repeating event, a
    /// plan built by the sample's raid, relations, a strategist and endings.
    fn story_sample() -> String {
        SAMPLE.replace("flags: [raids]", "flags: [raids, act1, paid, built]")
            + "\
events:
  act_one: {when: day >= 2, do: [\"message(Act one)\", set_flag(act1)]}
  act_two: {when: day >= 1, do: [\"mission(m1)\"]}
  bribe: {when: flag(act1), choices: [{text: Pay, do: [\"money(-1000)\", \"relation(enemy, 80)\", set_flag(paid)]}, {text: Refuse, do: [\"relation(enemy, -10)\"]}]}
  tick: {when: day >= 0, once: false, cooldown: 3d, check: daily, do: [\"news(Tick)\"]}
arcs: {main: {steps: [act_one, act_two]}}
plans:
  engine: {owner: enemy, stages: [{name: Core, count: 2}], start_when: flag(built), every: 1d, raid: raid, warnings: [{at: 50%, do: [\"message(Half built)\"]}], complete: [\"defeat(lit)\"]}
relations: {dynamic: true, start: {enemy: -60}, drift: 5}
strategist: {aggression: {start: 1, min: 0.5, max: 2, up: 0.25, down: 0.25}, calm_after_wins: 1}
endings: {lit: {text: The engine is lit}, saved: {text: Saved, victory: true}}
campaign_end: {victory: [{when: \"flag(saved_flag_never) or battles_won >= 99\", ending: saved}]}
encyclopaedia: {e1: {title: Act one, text: It began, unlock: arc(main) >= 1}}
"
    }

    #[test]
    fn an_entry_about_a_topic_opens_when_it_is_known() {
        let entry = "encyclopaedia: {p: {title: Plasma, category: Weapons, picture: textures/p.png, topic: plasma}}\n";
        let (d, errors) = build(&format!("{SAMPLE}{entry}"));
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let e = &d.story.encyclopaedia[0];
        assert_eq!((e.category.as_deref(), e.picture.as_deref()), (Some("Weapons"), Some("textures/p.png")));
        let mut c = Campaign::new(&d, 0, 1);
        assert!(c.open_entries(&d).is_empty());
        c.known[d.topic("plasma").unwrap()] = true;
        assert_eq!(c.open_entries(&d), [0]);
    }

    /// What a mission hands over, and a lot: drawn by the campaign's own random source, and
    /// not drawn at all where a mission asks for none.
    #[test]
    fn a_mission_hands_out_topics_pages_and_lots() {
        let page = "encyclopaedia: {paper: {title: A paper, text: Read me, given: yes}}\n";
        let (d, errors) = build(&format!("{SAMPLE}{page}"));
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let fought = |seed: u64, actions: &[&str]| {
            let mut c = Campaign::new(&d, 0, seed);
            let actions: Vec<String> = actions.iter().map(|a| a.to_string()).collect();
            c.mission_result(&d, "win", &actions, 0);
            c
        };
        // A page kept for a reward is not there by itself.
        assert!(Campaign::new(&d, 0, 1).open_entries(&d).is_empty());
        let mut c = fought(1, &["research(plasma)", "page(paper)"]);
        assert!(c.known[d.topic("plasma").unwrap()]);
        assert_eq!(c.open_entries(&d), [0]);
        assert!(c.notices.iter().any(|n| n.contains("A paper")), "{:?}", c.notices);
        // No lot, no draw.
        assert_eq!(fought(1, &["set_flag(a)"]).rng, fought(1, &[]).rng);
        let lot = "one_of(1: set_flag(a) & money(100) | 1: set_flag(b))";
        let mut seen = [false; 2];
        for seed in 0..40 {
            let c = fought(seed, &[lot]);
            let (a, b) = (c.flags.iter().any(|f| f == "a"), c.flags.iter().any(|f| f == "b"));
            assert!(a != b);
            seen[usize::from(b)] = true;
            assert_eq!(c.flags, fought(seed, &[lot]).flags, "the same save draws the same");
        }
        assert_eq!(seen, [true; 2]);
        // A name the campaign does not have is found, also inside a lot.
        let a = crate::script::action::parse("one_of(1: page(nothing_here))", crate::script::action::MISSION_ACTIONS);
        assert!(d.unknown_name(&a.unwrap()).unwrap().contains("nothing_here"));
    }

    fn run(c: &mut Campaign, d: &StrategyDef, hours: f64) -> Vec<Event> {
        let end = c.hours + hours;
        let mut all = Vec::new();
        while c.hours < end && c.story.ending.is_none() {
            all.extend(c.advance(d, end - c.hours));
        }
        all
    }

    /// An older save: a chapter that comes later has been told already, and one before it is new.
    #[test]
    fn a_chapter_that_was_told_already_does_not_hold_up_those_after_it() {
        let text = story_sample().replace("steps: [act_one, act_two]}", "steps: [act_two, act_one, bribe]}");
        let d = build(&text.replace("bribe: {when: flag(act1)", "bribe: {when: day >= 3")).0.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        let e = |id: &str| d.story.events.iter().position(|x| x.id == id).unwrap();
        c.story.fired[e("act_one")] = 1;
        c.story.last_fired[e("act_one")] = 0.0;
        run(&mut c, &d, 24.0 * 5.0);
        assert_eq!((c.story.fired[e("act_two")], c.story.fired[e("act_one")]), (1, 1));
        assert_eq!((c.story.arc_step[0], c.story.fired[e("bribe")]), (3, 1), "the story went on");
    }

    /// The game is saved before a battle. Left in the middle of a chapter's, the save has the
    /// chapter told but not settled: it is put again, with its card, until it is flown.
    #[test]
    fn a_chapter_left_in_the_middle_is_put_again_after_loading() {
        use crate::campaign::save::{read, write, PackRef};
        let packs = [PackRef { id: "t".into(), version: "1".into() }];
        let text = story_sample()
            .replace("do: [\"mission(m1)\"]", "do: [\"card(Chapter 1 | It begins)\", \"mission(m1)\"]")
            .replace("bribe: {when: flag(act1),", "bribe: {when: day >= 5, do: [\"card(Chapter 2 | A bribe)\"],")
            .replace("text: Pay, do: [", "text: Pay, do: [\"mission(m1)\", ")
            .replace("steps: [act_one, act_two]}", "steps: [act_one, act_two, bribe], retry: 3d}");
        let d = build(&text).0.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        run(&mut c, &d, 96.0);
        let again = |c: &Campaign| read(&write(c, &d, "t", &packs), &d, &packs).unwrap();
        let offer = Event::Mission { mission: "m1".into() };
        let back = again(&c).unsettled(&d);
        assert!(matches!(&back[..], [Event::Card { title, .. }, m] if title == "Chapter 1" && *m == offer), "{back:?}");
        c.chapter_flown(&d, "Chapter 1", "m1", "win");
        assert!(again(&c).unsettled(&d).is_empty());
        // A chapter that is a choice: put again until it is made, and then the battle it led to.
        run(&mut c, &d, 72.0);
        let bribe = d.story.events.iter().position(|x| x.id == "bribe").unwrap();
        assert_eq!(again(&c).unsettled(&d).last(), Some(&Event::Choice { event: bribe }));
        c.choose(&d, bribe, 0);
        assert_eq!(again(&c).unsettled(&d).last(), Some(&offer));
        c.chapter_flown(&d, "Chapter 2", "m1", "lose");
        assert!(c.unsettled(&d).is_empty(), "lost: it comes again by itself (`retry`)");
        // The other answer is no battle, and settles it.
        c.story.put(bribe, None);
        c.choose(&d, bribe, 1);
        assert!(c.unsettled(&d).is_empty());
    }

    #[test]
    fn delayed_events_wait_their_hours() {
        let text =
            SAMPLE.to_string() + "events:\n  arrive: {when: day >= 0, delay: [24h, 48h], do: [\"message(Arrived)\"]}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 9);
        // Checked daily: at the first day's end it is scheduled 24 - 48 hours on.
        let early = run(&mut c, &d, 25.0);
        assert!(!early.iter().any(|e| matches!(e, Event::Notice(t, _) if t == "Arrived")), "not at once");
        let at = c.story.pending_at[0].expect("scheduled");
        assert!((48.0..=72.0).contains(&at), "{at}");
        let later = run(&mut c, &d, 60.0);
        assert!(later.iter().any(|e| matches!(e, Event::Notice(t, _) if t == "Arrived")));
        assert_eq!(c.story.fired[0], 1);
    }

    /// `latest`: what a battle may bring early comes by itself on its last date, and once only.
    #[test]
    fn an_event_comes_for_certain_on_its_last_date() {
        let text = SAMPLE.to_string()
            + "events:\n  signal: {when: day >= 0, chance: 0%, check: after_battle, latest: day >= 5, do: [\"message(Signal)\"]}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 9);
        run(&mut c, &d, 24.0 * 4.0);
        assert_eq!(c.story.fired[0], 0);
        run(&mut c, &d, 24.0 * 4.0);
        assert_eq!(c.story.fired[0], 1);
    }

    /// A stage held at half wastes what arrives above that; `left:` warns by pieces to come.
    #[test]
    fn a_held_stage_counts_no_more_than_half() {
        let text = story_sample()
            .replace("saved_flag_never", "paid")
            .replace("{name: Core, count: 2}", "{name: Core, count: 4, half_until: flag(built)}")
            .replace("{at: 50%, do: [\"message(Half built)\"]}", "{left: 1, do: [\"message(One to go)\"]}");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        let mut ev = Vec::new();
        for _ in 0..5 {
            c.add_plan_progress(&d, 0, 1, &mut ev);
        }
        assert_eq!(c.story.plan_done[0], 2);
        assert!(ev.is_empty(), "{ev:?}");
        c.flags.push("built".into());
        c.add_plan_progress(&d, 0, 1, &mut ev);
        assert!(ev.iter().any(|e| matches!(e, Event::Notice(t, _) if t == "One to go")), "{ev:?}");
        c.add_plan_progress(&d, 0, 1, &mut ev);
        assert_eq!(c.story.plan_done[0], 4, "complete");
    }

    #[test]
    fn the_side_mission_scheduler_fires_the_first_qualifying_in_its_months() {
        let text = SAMPLE.to_string()
            + "events:\n  early: {check: scheduled, do: [\"message(Early)\"]}\n  late: {check: scheduled, do: [\"message(Late)\"]}\n\
               side_missions: {check_every: [6d, 9d], list: [{event: early, months: [2, 3], chance: 100%}, {event: late, months: [0, 99], chance: 100%}]}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 3);
        // Before month 2 only `late` qualifies; one mission per check.
        let events = run(&mut c, &d, 24.0 * 40.0);
        let (early, late) = (d.story.event("early").unwrap(), d.story.event("late").unwrap());
        assert_eq!((c.story.fired[early], c.story.fired[late]), (0, 1), "{events:?}");
        // In month 2 `early` comes first.
        run(&mut c, &d, 24.0 * 40.0);
        assert_eq!(c.story.fired[early], 1);
    }

    #[test]
    fn the_aliens_economy_raises_their_tech_level() {
        let text = SAMPLE.to_string()
            + "strategist: {economy: {income_every: 1d, income: \"100000\", split_every: 1d, ratios: [1, 0, 0], spend_every: 1d, research_per_downlink: 700000, downlinks: 1, tech_levels: [[150000, 400000]]}}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 3);
        assert_eq!(c.story.alien.tech, 1);
        run(&mut c, &d, 24.0 * 2.5);
        assert_eq!(c.story.alien.tech, 2, "{:?}", c.story.alien);
        run(&mut c, &d, 24.0 * 3.0);
        assert_eq!(c.story.alien.tech, 3, "{:?}", c.story.alien);
    }

    #[test]
    fn arcs_fire_in_order_with_choices_missions_and_cooldowns() {
        let (d, errors) = build(&story_sample().replace("saved_flag_never", "paid_never"));
        assert!(errors.iter().all(|e| !e.contains("events") && !e.contains("arcs")), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        let events = run(&mut c, &d, 30.0);
        // act_two's condition holds from day 1, but it is the arc's second step.
        assert!(!events.iter().any(|e| matches!(e, Event::Mission { .. })), "not before act one");
        let events = run(&mut c, &d, 48.0);
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t == "Act one")));
        assert!(events.iter().any(|e| matches!(e, Event::Mission { mission } if mission == "m1")), "{events:?}");
        assert_eq!(c.story.arc_step[0], 2);
        let bribe = d.story.event("bribe").unwrap();
        assert!(events.contains(&Event::Choice { event: bribe }));
        // Choosing to pay: money, standing (enemy no longer hostile: no raids), flag.
        let money = c.money;
        c.choose(&d, bribe, 0);
        assert_eq!(c.money, money - 1000.0);
        assert_eq!(c.story.standing("enemy"), 20.0);
        assert!(!c.raids_allowed(&d, "enemy"));
        // The repeating event: every 3 days, not every day.
        let ticks = c.messages.iter().filter(|m| m.text == "News: Tick").count();
        run(&mut c, &d, 24.0 * 6.0);
        let more = c.messages.iter().filter(|m| m.text == "News: Tick").count() - ticks;
        assert!((1..=3).contains(&more), "{more}");
        assert_eq!(c.encyclopaedia(&d).len(), 1);
    }

    #[test]
    fn a_chapters_mission_is_named_in_the_log() {
        let d = build(&story_sample().replace("saved_flag_never", "paid_never")).0.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        c.chapter_flown(&d, "Chapter 1", "m1", "killed");
        c.chapter_flown(&d, "Chapter 1", "m1", "win");
        let said: Vec<&str> = c.messages.iter().rev().take(2).map(|m| m.text.as_str()).collect();
        assert_eq!(said, ["Chapter 1: won", "Chapter 1: lost"]);
    }

    /// A chapter that was not won comes round once more, and only once; one that was won does not.
    #[test]
    fn a_lost_chapter_is_offered_once_more() {
        let text = story_sample()
            .replace("do: [\"mission(m1)\"]", "do: [\"card(Chapter 1 | It begins)\", \"money(5)\", \"mission(m1)\"]")
            .replace("steps: [act_one, act_two]}", "steps: [act_one, act_two], retry: 3d}");
        let d = build(&text).0.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        let offers = |events: &[Event]| events.iter().filter(|e| matches!(e, Event::Mission { .. })).count();
        assert_eq!(offers(&run(&mut c, &d, 96.0)), 1);
        c.chapter_flown(&d, "Chapter 1", "m1", "win");
        c.chapter_flown(&d, "Chapter 1", "another", "lose");
        assert!(c.story.retries.is_empty(), "won, and a mission that is not its own");
        c.chapter_flown(&d, "Chapter 1", "m1", "declined");
        assert_eq!(offers(&run(&mut c, &d, 70.0)), 0, "not yet");
        let again = run(&mut c, &d, 4.0);
        assert_eq!(offers(&again), 1);
        assert!(again.iter().any(|e| matches!(e, Event::Card { title, .. } if title == "Chapter 1")));
        assert_eq!(c.story.arc_step[0], 2, "the story does not step back");
        c.chapter_flown(&d, "Chapter 1", "m1", "lose");
        assert_eq!(offers(&run(&mut c, &d, 240.0)), 0, "there is no third time");
    }

    /// With the whole squadron out, a chapter is not missed: it comes when somebody is home. Even
    /// one that is never offered twice, and in a save from before this was so.
    #[test]
    fn a_chapter_nobody_was_there_to_fly_waits_for_a_craft() {
        use crate::campaign::save::{read, write, PackRef};
        let text = story_sample()
            .replace("steps: [act_one, act_two]}", "steps: [act_one, act_two], retry: 3d}")
            .replace("act_two: {", "act_two: {replayable: no, ")
            .replace("do: [\"mission(m1)\"]", "do: [\"card(Chapter 1 | It begins)\", \"mission(m1)\"]");
        let d = build(&text).0.unwrap();
        let chapter = d.story.events.iter().position(|e| e.id == "act_two").unwrap();
        let title = d.story.events[chapter].card_title().unwrap();
        let offers = |ev: &[Event]| ev.iter().filter(|e| matches!(e, Event::Mission { .. })).count();
        let mut c = Campaign::new(&d, 0, 4);
        while c.story.fired[chapter] == 0 {
            run(&mut c, &d, 1.0);
        }
        let homes: Vec<_> = c.craft.iter().map(|k| k.away).collect();
        c.craft.iter_mut().for_each(|k| k.away = Some((u32::MAX - 7, [9.0e6, 0.0])));
        assert!(c.ready_craft().is_none());
        // As the old version left it: a line in the log, and nothing to come.
        let mut old = c.clone();
        old.log(format!("{title}: no craft was ready to fly it"));
        let packs = [PackRef { id: "default".into(), version: "1".into() }];
        let back = read(&write(&old, &d, "default", &packs), &d, &packs).unwrap();
        c.chapter_flown(&d, title, "m1", "no craft");
        assert_eq!(back.story.retries, c.story.retries);
        let mut due = Vec::new();
        step(&mut c, &d, 1.0, &mut due);
        assert_eq!((offers(&due), c.story.retries.len()), (0, 1), "nobody is there yet");
        c.craft.iter_mut().zip(homes).for_each(|(k, away)| k.away = away);
        step(&mut c, &d, 1.0, &mut due);
        assert_eq!(offers(&due), 1);
        // Now it has been offered, and that was the only time.
        c.chapter_flown(&d, title, "m1", "lose");
        due.clear();
        step(&mut c, &d, 1.0, &mut due);
        assert_eq!(offers(&due), 0);
    }

    /// Two steps whose conditions both hold keep the arc's `gap` between them.
    #[test]
    fn steps_of_an_arc_keep_their_distance() {
        let text = story_sample().replace("steps: [act_one, act_two]}", "steps: [act_one, act_two], gap: 4d}");
        let d = build(&text).0.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        while c.story.arc_step[0] == 0 {
            run(&mut c, &d, 1.0);
        }
        let first = c.hours;
        run(&mut c, &d, 90.0);
        assert_eq!(c.story.arc_step[0], 1, "still within the four days");
        run(&mut c, &d, 34.0);
        assert_eq!(c.story.arc_step[0], 2, "from {first} to {}", c.hours);
    }

    #[test]
    fn an_event_script_counts_through_flags_and_sees_its_own_actions() {
        use crate::content::strategy::tests::build_with;
        let mut lib = crate::script::stmt::Library::default();
        lib.add(
            "scripts/chain.ois",
            "test/scripts/chain.ois",
            "def step() {\n  if not flag(step1) {\n    set_flag(step1)\n    \
             if flag(step1) { money(5) }   # an action takes effect at once\n  \
             } else if not flag(done) {\n    set_flag(done)\n    message(\"Chain complete\")\n  }\n}\n\
             def wrong() { goto(x) }\n",
        )
        .unwrap();
        let text = SAMPLE.replace("flags: [raids]", "flags: [raids, step1, done]")
            + "events:\n  chain: {when: day >= 0, once: false, cooldown: 1d, check: daily, do: [\"script(scripts/chain.ois:step)\"]}\n";
        let (d, errors) = build_with(&text, &lib);
        assert!(errors.iter().all(|e| !e.contains("chain")), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        let money = c.money;
        let events = run(&mut c, &d, 24.0 * 4.0);
        assert_eq!(c.money, money + 5.0);
        assert!(c.flags.iter().any(|f| f == "done"));
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t == "Chain complete")), "{events:?}");
        // A script that uses another context's action is an error on the event.
        let bad = text.replace("chain.ois:step", "chain.ois:wrong");
        let (_, errors) = build_with(&bad, &lib);
        assert!(
            errors.iter().any(|e| e.contains("events.chain") && e.contains("'goto'") && e.contains("campaign context")),
            "{errors:?}"
        );
    }

    #[test]
    fn plans_grow_from_shipments_that_get_through_and_can_end_the_campaign() {
        let (d, _) = build(&story_sample());
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        c.flags.push("built".into()); // starts the plan (the sample's own raids stay off)
        let events = run(&mut c, &d, 24.0 * 20.0);
        assert!(c.story.plan_started[0]);
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t == "Half built")), "{events:?}");
        assert_eq!(c.story.ending, d.story.ending("lit"), "two shipments got through: the engine is lit");
        assert!(events.iter().any(|e| matches!(e, Event::Ending { .. })));
    }

    #[test]
    fn the_debugger_fires_events_and_the_testbed_plays_to_a_chapter() {
        let (d, _) = build(&story_sample());
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        let e = d.story.event("bribe").unwrap();
        let events = c.fire_event(&d, e);
        assert_eq!(c.story.fired[e], 1);
        assert!(events.iter().any(|x| matches!(x, Event::Choice { .. })), "its choice is offered: {events:?}");
        let c = crate::campaign::autoplay_to_chapter(&d, Campaign::new(&d, 0, 4), 2, 400.0);
        assert!(c.story.arc_step[0] < 2, "chapter 2 has not come yet");
        let c = crate::campaign::autoplay_from(&d, c.clone(), c.hours / 24.0 + 0.25);
        assert!(c.story.arc_step[0] >= 2, "but it is the next thing to happen");
    }

    #[test]
    fn mission_outcomes_move_standings() {
        let (d, _) = build(&story_sample());
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        c.mission_result(&d, "win", &["relation(enemy, +15)".into()], 1);
        assert_eq!(c.story.standing("enemy"), -45.0);
        assert!(c.notices.is_empty(), "still the same stance: nothing to announce");
        c.mission_result(&d, "win", &["relation(enemy, +90)".into()], 1);
        assert!(c.notices.iter().any(|n| n.contains("enemy")), "a change of stance is announced: {:?}", c.notices);
    }

    #[test]
    fn relations_drift_and_the_strategist_answers_the_player() {
        let (d, _) = build(&story_sample());
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 4);
        run(&mut c, &d, 721.0);
        assert_eq!(c.story.standing("enemy"), -55.0, "drifts 5 towards 0 a month");
        assert_eq!(c.story.aggression, 1.25, "no wins: the rival grows bolder");
        c.battle_won();
        run(&mut c, &d, 720.0);
        assert_eq!(c.story.aggression, 1.0, "a win calms it");
        // Saved and loaded with the story.
        let packs = [crate::campaign::save::PackRef { id: "p".into(), version: "1".into() }];
        let text = crate::campaign::save::write(&c, &d, "x", &packs);
        assert_eq!(crate::campaign::save::read(&text, &d, &packs).unwrap(), c);
    }

    #[test]
    fn an_ending_names_the_black_hole_it_happened_at() {
        let mut def = build(&story_sample()).0.unwrap();
        def.story.endings[0].text = "It came from %s.".into();
        def.story.endings[1].text = "Peace at {system}.".into();
        let mut c = Campaign::new(&def, 0, 1);
        c.systems.iter_mut().for_each(|s| s.class = "yellow".into());
        assert_eq!(ending_text(&c, &def, 0), "It came from frontier.", "no black hole: plain words");
        c.systems[0].class = "black_hole".into();
        c.systems[0].name = "Vega".into();
        assert_eq!(ending_text(&c, &def, 0), "It came from Vega.");
        assert_eq!(ending_text(&c, &def, 1), "Peace at Vega.");
    }

    #[test]
    fn an_assignment_waits_until_it_is_won() {
        let (d, _) = build(SAMPLE);
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 1);
        let table = crate::script::action::EVENT_ACTIONS;
        let a = crate::script::action::parse("assignment(m1)", table).unwrap();
        let mut events = Vec::new();
        c.apply_actions(&d, &[a.clone(), a], &mut events);
        assert_eq!(c.story.assignments, ["m1"], "asked for twice, there once");
        assert!(matches!(&events[0], Event::Mission { mission } if mission == "m1"));
        c.assignment_flown("m1", "retreat");
        assert_eq!(c.story.assignments, ["m1"]);
        c.assignment_flown("m1", "win");
        assert!(c.story.assignments.is_empty());
    }
}
