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

/// Where a ship stands on the briefing's display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Ours,
    /// What the battle is about: a station, or what the mission protects.
    Ward,
    Theirs,
}

/// One ship of a battle.
#[derive(Debug, Clone, PartialEq)]
pub struct Ship {
    pub class: String,
    pub faction: String,
    pub side: Side,
    /// What is written by it: its class's name, or its own.
    pub caption: String,
    /// It has a name of its own (a pilot's, a capital ship's), which no `words:` replace.
    pub own_name: bool,
    /// The campaign's craft it is, for the player's squadron.
    pub craft: Option<usize>,
}

/// A battle waiting on the briefing screen.
pub struct Briefing {
    /// What starts it; `None` in a preview (`--screen <the briefing screen>`).
    pub next: Option<Next>,
    pub mission: String,
    pub title: String,
    pub text: String,
    pub ships: Vec<Ship>,
    /// The craft the box tells about, and the one the player flies.
    pub chosen: Option<usize>,
    pub flown: Option<usize>,
    /// When it was chosen, seconds after the display opened.
    pub chosen_at: f32,
    /// The card the box shows: 0 is the pilot, the others are the equipment.
    pub card: usize,
    /// The ships' places, found when the display is first drawn, and when that was.
    pub spots: Vec<super::muster::Spot>,
    pub opened: f64,
}

impl Briefing {
    fn new(next: Option<Next>, m: &MissionDef, text: String, ships: Vec<Ship>) -> Briefing {
        let chosen = ships.iter().find_map(|s| s.craft);
        let (mission, title) = (m.id.clone(), m.name.clone());
        Briefing {
            next,
            mission,
            title,
            text,
            ships,
            chosen,
            flown: chosen,
            chosen_at: 0.0,
            card: 0,
            spots: Vec::new(),
            opened: 0.0,
        }
    }
}

/// What the debriefing screen says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Debriefing {
    pub result: String,
    /// Everything in one text, for a screen without a table.
    pub text: String,
    /// The mission's own words about its end.
    pub story: String,
    pub tally: crate::campaign::debrief::Tally,
    pub seconds: f32,
    /// What became of the pilots, and what else the campaign noted.
    pub people: Vec<String>,
    pub notes: Vec<String>,
    /// The table's first line shown.
    pub first: usize,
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
    let m = m.pick(carry.roll.unwrap_or(0));
    let m = match stand_in {
        Some(s) => m.with_stand_in(s)?,
        None => m,
    };
    let m = match &carry.size {
        Some(s) if !s.classes.is_empty() => m.with_fleet(&s.classes),
        Some(s) => m.with_size(s.ships, s.escort.as_deref()),
        None => m,
    };
    let m = match &carry.band {
        Some(band) => m.with_band(band),
        None => m,
    };
    // (A battle over a base that is not about the base itself has no place for it.)
    let attacked = carry.attacked.as_ref().filter(|s| m.takes_ship(rules, &s.class));
    let m = m.with_ships(attacked, &carry.escorts, None)?;
    let m = match &carry.hulk {
        Some(h) => m.with_hulk(carry.attacked.is_none().then_some(h.hull), h.rescue),
        None => m,
    };
    let mates: Vec<(String, String)> = carry.squadron.iter().map(|m| (m.class.clone(), m.name.clone())).collect();
    let m = m.with_squadron(&mates, rules.flight.squadron_spacing);
    let tugs: Vec<_> = carry.grapplers.iter().map(|t| (t.class.clone(), t.name.clone(), t.hull)).collect();
    let m = m.with_grapplers(&tugs);
    let mut m = match &carry.help {
        Some(help) => m.with_help(help),
        None => m,
    };
    m.names.clone_from(&carry.names);
    Ok(match carry.roll {
        // Who comes is known now, and with it who of them comes in something better.
        Some(seed) => crate::content::escalation::escalate(rules, &m.settled(seed), &carry.fits),
        None => m,
    })
}

/// Every ship that will be there: the player's craft (`ship`), then the mission's roles.
/// `stances` are the campaign's relations, which override the factions' own hostility. (A
/// role whose number is still open shows the most it can send.)
pub fn ships(rules: &Ruleset, m: &MissionDef, ship: Option<&str>, stances: &[(String, bool)]) -> Vec<Ship> {
    use crate::content::rules::ShipKind;
    let mut out: Vec<Ship> = Vec::new();
    let me = ship.and_then(|s| rules.ship_id(s));
    let entry = |class: &crate::content::rules::ShipClass, faction, side, own: Option<&String>| Ship {
        class: class.id.clone(),
        faction: rules.faction(faction).id.clone(),
        side,
        caption: own.unwrap_or(&class.name).clone(),
        own_name: own.is_some(),
        craft: None,
    };
    if let Some(id) = me {
        out.push(entry(rules.ship(id), rules.ship(id).faction, Side::Ours, None));
    }
    for role in m.roles.iter().filter(|r| !r.surprise) {
        for k in 0..role.count.1 as usize {
            // A settled role lists its members one by one; else the first class it can send.
            let own = role.classes.get(k).filter(|_| role.settled);
            let Some(id) = own.into_iter().chain(&role.classes).find_map(|c| rules.ship_id(c)) else { break };
            let class = rules.ship(id);
            let faction = role.faction.as_deref().and_then(|f| rules.faction_id(f)).unwrap_or(class.faction);
            // The mission's own enemies first (`hostile:`): they are that in this battle only.
            let here = m.hostile.iter().any(|(a, b)| {
                let pair = (rules.faction_id(a), rules.faction_id(b));
                let mine = me.map(|me| rules.ship(me).faction);
                mine.is_some() && (pair == (mine, Some(faction)) || pair == (Some(faction), mine))
            });
            let hostile = stances
                .iter()
                .find(|(f, _)| rules.faction_id(f) == Some(faction))
                .map(|(_, h)| *h)
                .filter(|_| !here)
                .unwrap_or_else(|| here || me.is_none_or(|me| rules.hostile(rules.ship(me).faction, faction)));
            let side = match (class.kind, hostile) {
                (ShipKind::Station | ShipKind::Ground, _) => Side::Ward,
                (_, false) if role.protect => Side::Ward,
                (_, true) => Side::Theirs,
                (_, false) => Side::Ours,
            };
            out.push(entry(class, faction, side, role.named.as_ref()));
        }
    }
    // They appear one after another: ours, what is at stake, then the enemy.
    out.sort_by_key(|s| s.side as u8);
    out
}

/// What a pilot is called on the display: their callsign, else their last name.
fn called(name: &str) -> String {
    match super::boxes::name_parts(name) {
        (_, call) if !call.is_empty() => call,
        (whole, _) => whole.split_whitespace().last().unwrap_or_default().to_string(),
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
        lines.push(objective(what, *met));
    }
    lines.extend(notes.iter().cloned());
    lines.join("\n")
}

/// An optional objective and whether it was met.
fn objective(what: &str, met: bool) -> String {
    format!("{}: {}", what.replace('_', " "), if met { "done" } else { "not done" })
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

    /// The seed of a battle of `mission` that begins now.
    pub(super) fn battle_seed(&self, mission: &str) -> u64 {
        let sum = mission.bytes().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
        self.campaign.hours.to_bits() ^ sum
    }

    /// A battle about to start waits on the briefing screen, if the campaign has one;
    /// anything else (and any battle without one) goes ahead.
    pub(super) fn brief(&mut self, rules: &Ruleset, def: &StrategyDef, next: Next) -> Next {
        let mut next = next;
        // The dice are thrown now, so that the ships shown are the ships that come. From the
        // hour and the mission: called off and briefed again, it is the same battle.
        if let Next::CampaignBattle { mission, ship, stances, carry, .. } = &mut next {
            let roll = *carry.roll.get_or_insert(self.battle_seed(mission));
            carry.names = self.battle_names(def);
            // What the enemies fly and carry grows with the rival's technology and the player's.
            carry.fits = self.campaign.fit_context(def, rules, ship.as_deref(), stances.clone());
            carry.fits.lot = roll;
        }
        self.draw_help(rules, def, &mut next);
        let Next::CampaignBattle { mission, ship, stances, stand_in, carry, .. } = &next else { return next };
        let Some(screen) = rules.briefing_screen.clone().filter(|s| self.has_screen(rules, Some(s))) else {
            return next;
        };
        // A mission that cannot be made is refused where battles start, with its message.
        let Ok(m) = mission_of(rules, mission, stand_in.as_deref(), carry) else { return next };
        let mut ships = ships(rules, &m, ship.as_deref(), stances);
        let squadron: Vec<usize> =
            self.flying_craft.into_iter().chain(carry.squadron.iter().map(|m| m.craft)).collect();
        self.name_ships(&mut ships, &squadron);
        let text = self.brief_text(def, &m, &ships);
        let mut briefing = Briefing::new(Some(next), &m, text, ships);
        // A chapter of the story goes by its own title.
        if let (Some(PendingBattle::Story), Some(chapter)) = (self.flying, &self.chapter) {
            briefing.title = chapter.clone();
        }
        self.briefing = Some(briefing);
        self.text_of.clear();
        if let Some(h) = self.history.as_mut() {
            h.push(&screen);
        }
        Next::Stay
    }

    /// Whether somebody comes to help in the battle about to start (`relations.allies`). Drawn
    /// here, once, from the battle's own seed: the same battle briefed again has the same friends.
    fn draw_help(&self, rules: &Ruleset, def: &StrategyDef, next: &mut Next) {
        let Next::CampaignBattle { mission, ship, stand_in, carry, .. } = next else { return };
        // (Who flies a raid with the player has come already.)
        if carry.help.is_some() || self.flying == Some(PendingBattle::Joint) {
            return;
        }
        let Some(me) = ship.as_deref().and_then(|s| rules.ship_id(s)).map(|id| rules.ship(id).faction) else { return };
        let Ok(m) = mission_of(rules, mission, stand_in.as_deref(), carry) else { return };
        carry.help = self.campaign.help_in(def, rules, &m, &rules.faction(me).id, carry.roll.unwrap_or(0));
    }

    /// `--screen <the briefing screen>[:<mission>]`: something to show on it, the named mission
    /// or the first raid's.
    pub(super) fn preview_briefing(&mut self, rules: &Ruleset, def: &StrategyDef, mission: Option<&str>) {
        let Some(id) = mission.or(def.raids.first().map(|r| r.mission.as_str())) else { return };
        let Some(m) = rules.missions.iter().find(|m| m.id == id) else {
            eprintln!("--screen: the campaign has no mission '{id}'");
            return;
        };
        let ship = self.campaign.craft.first().map(|c| def.hulls[c.hull].id.as_str());
        // Everybody who is ready, as many as fly together. (A campaign that has just begun has
        // nobody in a craft yet: for the picture's sake somebody takes one.)
        if super::launch::ready(&self.campaign, def, self.base).is_empty() {
            let base = self.base;
            let craft = (0..self.campaign.craft.len()).filter(|k| self.campaign.craft[*k].base == base);
            let craft: Vec<usize> = craft.collect();
            let free = self.campaign.pilots.iter_mut().filter(|p| p.craft.is_none());
            free.zip(craft).for_each(|(p, k)| p.craft = Some(k));
        }
        let mut squadron = super::launch::ready(&self.campaign, def, self.base);
        squadron.truncate(if def.max_launch == 0 { usize::MAX } else { def.max_launch });
        // A raid's mission is a real battle: its contact beside the base, met by the base's
        // ready craft. Launching it flies the same battle as an interception does.
        let next = def.raids.iter().position(|r| r.mission == m.id).and_then(|raid| self.stage_raid(def, raid, id));
        let craft = |k: &usize| &self.campaign.craft[*k];
        let mates: Vec<(String, String)> =
            squadron.iter().skip(1).map(|k| (def.hulls[craft(k).hull].id.clone(), craft(k).name.clone())).collect();
        // (Launched from here it is the battle shown, with the enemies the campaign has by now.)
        let mut fits = self.campaign.fit_context(def, rules, ship, self.stances(def));
        fits.lot = 5;
        let m = m.with_squadron(&mates, rules.flight.squadron_spacing).settled(fits.lot);
        let m = crate::content::escalation::escalate(rules, &m, &fits);
        let mut next = next;
        if let Some(Next::CampaignBattle { carry, .. }) = &mut next {
            (carry.roll, carry.fits) = (Some(fits.lot), fits);
        }
        let mut ships = ships(rules, &m, ship, &[]);
        self.name_ships(&mut ships, &squadron);
        let text = self.brief_text(def, &m, &ships);
        self.briefing = Some(Briefing::new(next, &m, text, ships));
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
            piece: None,
            leaves_at: None,
        });
        for k in craft {
            self.campaign.craft[k].away = Some((id, pos));
        }
        Some(self.fly(def, lead, mission.to_string(), PendingBattle::Contact(id)))
    }

    /// `--screen <the debriefing screen>`: a made-up battle to show on it, with some of
    /// everything the campaign counts.
    pub(super) fn preview_debriefing(&mut self, def: &StrategyDef) {
        let on = |k: usize| def.debrief.rows.get(k).and_then(|r| r.on.first()).cloned().unwrap_or_default();
        let actions = [on(0), on(0), on(0), on(1), on(2)];
        let goods: Vec<usize> = (0..def.items.len()).rev().step_by(3).take(3).collect();
        let report = BattleReport {
            result: "win".into(),
            text: "The mission's own words about how it ended stand here.".into(),
            kills: 4,
            losses: 1,
            seconds: 312.0,
            optional: vec![("an_optional_objective".into(), true)],
            ..Default::default()
        };
        self.campaign.tally = Some(crate::campaign::debrief::tally(def, true, &actions, &goods));
        let notes = (1..=8).map(|n| format!("What the campaign noted, line {n}")).collect();
        let people = self.campaign.pilots.first().map(|p| def.debrief.injured.replacen("%s", &p.name, 1));
        self.debriefing = self.account(def, &report, people.into_iter().collect(), notes);
    }

    /// What the debriefing says of a battle.
    fn account(
        &mut self,
        def: &StrategyDef,
        report: &BattleReport,
        people: Vec<String>,
        notes: Vec<String>,
    ) -> Debriefing {
        // (A battle left early was not settled by the campaign: nothing was scored in it.)
        let tally = self.campaign.tally.take();
        let tally = tally.unwrap_or_else(|| crate::campaign::debrief::tally(def, report.result == "win", &[], &[]));
        // What the campaign logs about goods stands in the table already.
        let listed = |n: &String| tally.lines.iter().any(|l| n.strip_prefix("Recovered: ") == Some(l.name.as_str()));
        let mut extra: Vec<String> = report.optional.iter().map(|(what, met)| objective(what, *met)).collect();
        extra.extend(notes.iter().filter(|n| !listed(n)).cloned());
        Debriefing {
            result: result_title(&report.result).into(),
            text: debrief_text(report, &notes),
            story: report.text.clone(),
            seconds: report.seconds,
            people,
            notes: extra,
            first: 0,
            tally,
        }
    }

    /// The mission's briefing with the names of this battle.
    fn brief_text(&self, def: &StrategyDef, m: &MissionDef, ships: &[Ship]) -> String {
        let names = self.battle_names(def);
        m.brief(&|key| match key {
            "enemy" => ships.iter().find(|s| s.side == Side::Theirs).map(|s| s.caption.clone()),
            _ => names.iter().find(|(k, _)| k == key).map(|(_, name)| name.clone()),
        })
    }

    /// The names of the battle about to be flown: where it is, which base is attacked, whose
    /// outpost is there.
    fn battle_names(&self, def: &StrategyDef) -> Vec<(String, String)> {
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
            Some(PendingBattle::Joint) => c.raid_place().and_then(nearest),
            Some(PendingBattle::Story) | None => base.map(|b| b.system),
        };
        // (Each system has one owner for its outposts, whether one stands there or not.)
        let owner = system.and_then(|s| Some(def.outposts.as_ref()?.owner(s)?.to_string()));
        let names = [
            ("system", system.map(|s| c.systems[s].name.clone())),
            ("base", base.map(|b| b.name.clone())),
            ("ship", base.filter(|b| b.ship.is_some()).map(|b| b.name.clone())),
            ("raid", contact.map(|x| def.raids[x.raid].name.clone())),
            ("corporation", owner),
        ];
        let mut names: Vec<(String, String)> =
            names.into_iter().filter_map(|(key, name)| Some((key.to_string(), name?))).collect();
        if self.flying == Some(PendingBattle::Joint) {
            names.extend(c.joint_names(def).into_iter().filter(|(key, _)| key != "system"));
        }
        names
    }

    /// Writes the pilots of the player's `squadron` (craft, the player's first) by their ships:
    /// the player's is the first ship, the others are those the mission names after a craft.
    fn name_ships(&self, ships: &mut [Ship], squadron: &[usize]) {
        let c = &self.campaign;
        let mut left = squadron.to_vec();
        for (n, ship) in ships.iter_mut().filter(|s| s.side == Side::Ours).enumerate() {
            let it = match n {
                0 => (!left.is_empty()).then_some(0),
                _ => left.iter().position(|k| ship.own_name && c.craft.get(*k).is_some_and(|x| x.name == ship.caption)),
            };
            let Some(k) = it.map(|i| left.remove(i)) else { continue };
            ship.craft = Some(k);
            if let Some(p) = c.pilots.iter().find(|p| p.craft == Some(k)) {
                (ship.caption, ship.own_name) = (called(&p.name), true);
            }
        }
    }

    /// The player takes craft `k` of the squadron into the battle being briefed; whoever had
    /// been the player's flies along instead.
    pub(super) fn take_over(&mut self, def: &StrategyDef, b: &mut Briefing, k: usize) {
        b.flown = Some(k);
        let Some(pending) = self.flying else { return };
        let Some(Next::CampaignBattle { mission, carry, .. }) = &b.next else { return };
        let (mission, roll, help, fits) = (mission.clone(), carry.roll, carry.help.clone(), carry.fits.clone());
        let mut next = self.fly(def, k, mission, pending);
        if let Next::CampaignBattle { carry, .. } = &mut next {
            (carry.roll, carry.help, carry.fits) = (roll, help, fits);
            carry.names = self.battle_names(def);
        }
        b.next = Some(next);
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
            // (The invitation still stands in the campaign, which asks again.)
            Some(PendingBattle::Joint) | None => {}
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
    /// `people`: what became of the pilots.
    pub(super) fn debrief(
        &mut self,
        rules: &Ruleset,
        def: &StrategyDef,
        report: &BattleReport,
        noted: usize,
        people: Vec<String>,
    ) {
        let Some(screen) = rules.debriefing_screen.clone().filter(|s| self.has_screen(rules, Some(s))) else {
            return;
        };
        let notes: Vec<String> = self.campaign.messages.iter().skip(noted).map(|m| m.text.clone()).collect();
        self.debriefing = self.account(def, report, people, notes);
        self.banner = None;
        self.text_of.clear();
        if let Some(h) = self.history.as_mut() {
            h.push(&screen);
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
    /// Its own arrows (`up:`, `down:`) are drawn while there is more that way.
    pub(super) fn draw_live_text(
        &mut self,
        ctx: &AppContext,
        pack: usize,
        wd: &crate::content::screens::WidgetDef,
        s: &str,
        layout: &crate::hud::Layout,
        input: &Input,
    ) {
        let ui = &ctx.ui;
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
        let more = [self.text_line > 0, self.text_line + fit < lines];
        for (k, arrow) in [&wd.list.up, &wd.list.down].into_iter().enumerate() {
            let Some(arrow) = arrow.as_ref().filter(|_| more[k]) else { continue };
            if self.scroll_arrow(ctx, arrow, k, true, pack, layout, input) {
                self.text_line = if k == 0 { self.text_line - 1 } else { self.text_line + 1 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ship_of_a_battle_has_its_side() {
        let rules = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        })
        .unwrap()
        .rules;
        let m = rules.missions.iter().find(|m| m.id == "convoy_ambush").unwrap();
        let mates = [("comet".to_string(), "Comet-2".to_string())];
        let list =
            ships(&rules, &m.with_squadron(&mates, rules.flight.squadron_spacing).settled(5), Some("comet"), &[]);
        let of = |side| list.iter().filter(|s| s.side == side).count();
        assert_eq!((of(Side::Ours), of(Side::Ward)), (2, 2));
        assert!(of(Side::Theirs) >= 2);
        // Ours come first, then what is at stake; the wingman is written by its own name.
        assert!(list.windows(2).all(|w| w[0].side as u8 <= w[1].side as u8));
        assert_eq!((list[1].caption.as_str(), list[1].own_name, list[0].own_name), ("Comet-2", true, false));
        // The campaign's relations override the factions' own.
        let peace: Vec<(String, bool)> = rules.factions.iter().map(|f| (f.id.clone(), false)).collect();
        let calm = ships(&rules, &m.settled(5), Some("comet"), &peace);
        assert!(calm.iter().all(|s| s.side != Side::Theirs));
        // But a mission's own enemies are enemies: the companies' guards in a raid with pirates.
        let raid = rules.missions.iter().find(|m| m.id == "joint_freighters").unwrap().settled(5);
        for stances in [&peace[..], &[]] {
            let list = ships(&rules, &raid, Some("comet"), stances);
            let side = |class: &str| list.iter().find(|s| s.class.contains(class)).unwrap().side;
            assert_eq!((side("company_guard"), side("rod")), (Side::Theirs, Side::Ours));
        }
    }

    /// A battle over a base has the base's own guns, and one over something else near it has none
    /// of it.
    #[test]
    fn a_battle_over_a_base_has_the_base_as_it_stands() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        let rules = content.unwrap().rules;
        let def = rules.strategy.as_ref().unwrap();
        let c = crate::campaign::Campaign::new(def, 0, 1);
        let base = c.ship_in_battle(def, 0).expect("a Guard base fights as it is");
        let at =
            |class: &str| -> Vec<&str> { base.modules.iter().filter(|m| m.1 == class).map(|m| m.0.as_str()).collect() };
        assert_eq!(at("base_battery"), ["turret1"], "one gun to begin with, at the top");
        assert_eq!(at("base_hangar"), ["bay1"], "the hangar is on a pod");
        assert_eq!(at("guard_shield_generator").len(), 2);
        // Each kind of module looks like nothing else.
        let view = def.base_types[c.bases[0].base_type].view.as_ref().unwrap();
        let mut looks: Vec<&str> = def.modules.iter().filter_map(|m| view.class_of(m)).collect();
        looks.sort_unstable();
        looks.dedup();
        assert_eq!(looks.len(), def.modules.len());
        let carry = CampaignCarry { attacked: Some(base), ..Default::default() };
        let role = |mission: &str| {
            let m = mission_of(&rules, mission, None, &carry).unwrap();
            m.roles.into_iter().find(|r| r.ship.is_some())
        };
        let station = role("defend_station").expect("the base is in it");
        assert_eq!(station.named.as_deref(), Some("Gatehouse"));
        assert_eq!(station.modules.unwrap().iter().filter(|m| m.1 == "base_battery").count(), 1);
        assert!(role("convoy_ambush").is_none(), "a convoy is not the base");
    }

    /// The grapplers of a convoy battle are what the radar rings, and nothing else in it.
    #[test]
    fn the_craft_a_mission_turns_on_are_told_to_the_radar() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        })
        .unwrap();
        let rules = std::sync::Arc::new(content.rules.clone());
        let def = rules.missions.iter().find(|m| m.id == "convoy_ambush").unwrap();
        let shapes = std::sync::Arc::new(crate::soak::collision_shapes(&content));
        let (mut w, mut run) = crate::mission::MissionRun::start(def, rules.clone(), shapes, None).unwrap();
        let told = |w: &crate::sim::World| crate::sim::targeting::priorities(w, run.player);
        assert!(told(&w).is_empty(), "none is there yet");
        for _ in 0..60 * 70 {
            w.step();
            run.update(&mut w);
            if !crate::sim::targeting::priorities(&w, run.player).is_empty() {
                break;
            }
        }
        let ringed = crate::sim::targeting::priorities(&w, run.player);
        assert!(!ringed.is_empty());
        assert!(ringed.iter().all(|id| rules.ship(w.ships[id.index as usize].class).id == "grappler"));
    }

    #[test]
    fn a_pilot_is_called_by_callsign_or_last_name() {
        assert_eq!(
            (called("Ann \"Ace\" Lee"), called("Bo Van Dyke"), called("")),
            ("Ace".into(), "Dyke".into(), "".into())
        );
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
