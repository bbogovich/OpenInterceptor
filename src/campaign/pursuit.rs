//! # The chase: raiders with a target, and craft that try to stop them on the way
//!
//! With `pursuit:` a battle over a place is fought at that place. Raiders bound for a base, a
//! colony or a facility do not stop because somebody comes to meet them: at the first meeting
//! they are caught only now and then (`catch`); otherwise they break through and run for their
//! target a little faster than the craft behind them (`pace`), which may still catch them, with
//! a small chance each hour (`chase`). A battle on the way is the raid's `en_route` mission.
//!
//! What is left of the raiders after such a battle flies on, with the losses and the damage it
//! took ([`Chase::band`]). At a base they stay `siege` hours before they strike, and whoever is
//! there or comes home in that time has to fight them.
//!
//! What is remembered about a raid is a list of its own ([`Campaign::chases`]), found by the
//! contact's number, rather than more fields in every [`Contact`]: most contacts are never
//! chased. Without the key (the original's rules) nothing here happens.

use super::*;
use crate::content::strategy::Pursuit;

/// A craft of the enemy's that lived through a battle: its class and the hull it has left (0–1).
pub type Survivor = (String, f32);

/// What is remembered of one band of raiders with a target.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chase {
    pub contact: u32,
    /// How fast it runs, once it has broken through (map units per hour).
    pub speed: Option<f32>,
    /// It has been met: the hour of the next chance to catch it.
    pub next_try: Option<f64>,
    /// It is at the base it came for: the hour it strikes.
    pub until: Option<f64>,
    /// The player has been told that it is nearly there.
    pub warned: bool,
    /// What is left of it after a battle (`None`: nobody has fought it yet).
    pub band: Option<Vec<Survivor>>,
}

impl Campaign {
    pub(super) fn contact(&self, id: u32) -> Option<&Contact> {
        self.contacts.iter().find(|c| c.id == id)
    }

    fn chase(&self, id: u32) -> Option<&Chase> {
        self.chases.iter().find(|c| c.contact == id)
    }

    /// The entry for contact `id`, made when there is none.
    fn chase_mut(&mut self, id: u32) -> &mut Chase {
        let k = self.chases.iter().position(|c| c.contact == id).unwrap_or_else(|| {
            self.chases.push(Chase { contact: id, ..Default::default() });
            self.chases.len() - 1
        });
        &mut self.chases[k]
    }

    /// The rules of the chase, if contact `id` is one that makes for a target.
    fn bound<'a>(&self, def: &'a StrategyDef, id: u32) -> Option<&'a Pursuit> {
        let c = self.contact(id)?;
        let raid = &def.raids[c.raid];
        let flies = c.leaves_at.is_none() && c.plan.is_none() && !self.is_visitor(id);
        let aims = self.prey_of(id).is_some() || (raid.en_route.is_some() && raid.strikes);
        def.pursuit.as_ref().filter(|_| flies && aims)
    }

    /// Whether contact `id` is at the place it flies to.
    pub fn at_target(&self, id: u32) -> bool {
        self.contact(id).is_some_and(|c| c.route.is_empty() && distance(c.pos, c.dest) < 1.0)
    }

    /// Whether contact `id` is still on its way to a target, so that a battle with it now is
    /// not yet the battle over that target.
    pub fn on_its_way(&self, def: &StrategyDef, id: u32) -> bool {
        self.bound(def, id).is_some() && !self.at_target(id)
    }

    /// Where craft sent after contact `id` fly first: to what it is after, if it is after
    /// something, else to where it is now.
    pub(super) fn meeting_point(&self, def: &StrategyDef, c: &Contact) -> [f32; 2] {
        match self.prey_of(c.id).is_some() || self.bound(def, c.id).is_some() {
            true => c.dest,
            false => c.pos,
        }
    }

    /// How fast contact `c` flies, map units per hour.
    pub fn contact_speed(&self, def: &StrategyDef, c: &Contact) -> f32 {
        let own = def.raids[c.raid].speed;
        self.chase(c.id).and_then(|x| x.speed).map_or(own, |s| s.max(own))
    }

    /// The hours contact `c` still needs to where it is going.
    pub fn hours_out(&self, def: &StrategyDef, c: &Contact) -> f32 {
        let (mut way, mut at) = (0.0, c.pos);
        for p in c.route.iter().copied().chain(std::iter::once(c.dest)) {
            way += distance(at, p);
            at = p;
        }
        way / self.contact_speed(def, c).max(1.0)
    }

    /// Tells the player, once, that raiders are nearly at their target (`pursuit.alarm`).
    fn alarm(&mut self, def: &StrategyDef, hours: f32, events: &mut Vec<Event>) {
        for k in 0..self.contacts.len() {
            let c = &self.contacts[k];
            let id = c.id;
            let near = self.in_sight(def, c) && self.on_its_way(def, id) && self.hours_out(def, c) <= hours;
            if !near || self.fighting(id) || self.chase(id).is_some_and(|x| x.warned) {
                continue;
            }
            let text = format!("{}: about to reach {}", def.raids[c.raid].name, self.aim(def, id));
            self.chase_mut(id).warned = true;
            self.notice(text, NoticeKind::Contact, events);
        }
    }

    /// What is left of the raiders `id` after an earlier battle.
    pub fn band_of(&self, id: u32) -> Option<&[Survivor]> {
        self.chase(id)?.band.as_deref()
    }

    /// The base the raiders `id` are at, and the hours until they strike it.
    pub fn siege_of(&self, id: u32) -> Option<(usize, f64)> {
        let until = self.chase(id)?.until.filter(|t| *t > self.hours)?;
        Some((self.contact(id)?.target_base.filter(|_| self.at_target(id))?, until - self.hours))
    }

    /// The raiders waiting to strike base `b`.
    fn besieger(&self, b: usize) -> Option<u32> {
        self.contacts.iter().map(|c| c.id).find(|&id| self.siege_of(id).is_some_and(|(at, _)| at == b))
    }

    /// Whether craft `k` could fight now: with a pilot fit to fly, and guns.
    fn fights(&self, def: &StrategyDef, k: usize) -> bool {
        let ready = |p: &Pilot| p.craft == Some(k) && p.state == PilotState::Ready;
        !self.is_transport(def, k) && !self.craft[k].adrift && self.pilots.iter().any(ready)
    }

    /// The hours craft `k` still has to fly.
    fn hours_to_go(&self, def: &StrategyDef, k: usize) -> f32 {
        let Some((_, mut at)) = self.craft[k].away else { return 0.0 };
        let mut way = 0.0;
        for p in self.way_ahead(def, k) {
            way += distance(at, p);
            at = p;
        }
        way / (self.craft_speed(def, k) * self.fuel_factor(def, k)).max(1.0)
    }

    /// The raiders `id` run a little faster than the fastest of `craft`.
    fn outrun(&mut self, def: &StrategyDef, id: u32, fastest: f32) {
        let Some(p) = &def.pursuit else { return };
        let speed = fastest * p.pace;
        let x = self.chase_mut(id);
        x.speed = Some(x.speed.unwrap_or(0.0).max(speed));
    }

    /// The fastest of `craft`, map units per hour.
    pub(super) fn fastest(&self, def: &StrategyDef, craft: &[usize]) -> f32 {
        craft.iter().map(|&k| self.craft_speed(def, k)).fold(0.0, f32::max)
    }

    /// A squadron has come up with contact `id`: whether that is a battle. Raiders on their way
    /// to a target mostly break through.
    pub(super) fn engages(&mut self, def: &StrategyDef, id: u32, events: &mut Vec<Event>) -> bool {
        let Some(p) = self.bound(def, id) else { return true };
        if self.at_target(id) {
            self.muster(def, id);
            return true;
        }
        // Met before: from then on it is `press_chase`'s to say.
        if self.chase(id).is_some_and(|x| x.next_try.is_some()) {
            return false;
        }
        self.chase_mut(id).next_try = Some(self.hours + 1.0);
        if self.roll() < p.catch {
            return true;
        }
        let party = self.sent_to(id);
        let fastest = self.fastest(def, &party);
        self.outrun(def, id, fastest);
        let c = self.contacts.iter().find(|c| c.id == id);
        // (Close to its target already, this is warning enough.)
        if c.is_some_and(|c| self.hours_out(def, c) <= p.alarm) {
            self.chase_mut(id).warned = true;
        }
        let c = self.contacts.iter().find(|c| c.id == id);
        let name = c.map(|c| def.raids[c.raid].name.clone()).unwrap_or_default();
        let who = party.first().map(|&k| self.craft[k].name.clone()).unwrap_or_default();
        let text = format!("{name}: broke through past {who}, now running for {}", self.aim(def, id));
        self.notice(text, NoticeKind::Contact, events);
        false
    }

    /// What the raiders `id` are after, by name.
    pub fn aim(&self, def: &StrategyDef, id: u32) -> String {
        // Where lanes the player does not know take it is anybody's guess.
        if self.contact(id).is_some_and(|c| !self.course_known(def, c)) {
            return "parts unknown".into();
        }
        if let Some(prey) = self.prey_of(id) {
            return self.prey_name(def, prey);
        }
        match self.contact(id) {
            Some(Contact { target_base: Some(b), .. }) => self.bases[*b].name.clone(),
            Some(c) => match &self.systems[self.nearest_system(c.dest)] {
                // (A star the player does not know of keeps its name to itself.)
                s if s.hidden => "parts unknown".into(),
                s => s.name.clone(),
            },
            None => String::new(),
        }
    }

    /// Once an hour, the craft close behind raiders that broke through may catch them.
    pub(super) fn press_chase(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        let Some(p) = &def.pursuit else { return };
        // (A raid that is gone is forgotten.)
        let Campaign { chases, contacts, .. } = self;
        chases.retain(|x| contacts.iter().any(|c| c.id == x.contact));
        self.alarm(def, p.alarm, events);
        for k in 0..self.chases.len() {
            let id = self.chases[k].contact;
            if self.chases[k].next_try.is_none_or(|t| t > self.hours)
                || !self.on_its_way(def, id)
                || self.fighting(id)
                || self.contact(id).is_some_and(|c| self.out_of_sight(def, c))
            {
                continue;
            }
            self.chases[k].next_try = Some(self.hours + 1.0);
            let Some(at) = self.contact(id).map(|c| c.pos) else { continue };
            let close = |j: &usize| {
                let far = self.craft[*j].away.map_or(f32::MAX, |(_, pos)| distance(pos, at));
                far <= self.craft_speed(def, *j)
            };
            let behind: Vec<usize> = self.sent_to(id).into_iter().filter(close).collect();
            let busy = events.iter().any(|e| matches!(e, Event::Battle { .. }));
            if behind.is_empty() || busy || self.roll() >= p.chase {
                continue;
            }
            for j in behind {
                self.craft[j].away = Some((id, at));
                self.craft[j].route.clear();
            }
            events.push(Event::Battle { contact: id });
        }
    }

    /// The raiders `id` have reached their target: whether they wait there before they strike.
    /// Craft at that base take off at once, unless others are due in time to fight with them.
    pub(super) fn besiege(&mut self, def: &StrategyDef, id: u32, events: &mut Vec<Event>) -> bool {
        let Some(p) = self.bound(def, id).filter(|p| p.siege > 0.0) else { return false };
        if self.prey_of(id).is_some() {
            return false; // `threats` wears those down
        }
        let first = self.chase(id).is_none_or(|x| x.until.is_none());
        if first {
            self.chase_mut(id).until = Some(self.hours + p.siege as f64);
            if let Some(c) = self.contacts.iter_mut().find(|c| c.id == id) {
                c.detected = true;
            }
        }
        let until = self.chase(id).and_then(|x| x.until).unwrap_or(self.hours);
        if self.hours >= until {
            return false;
        }
        let left = (until - self.hours) as f32;
        let base = self.contact(id).and_then(|c| c.target_base);
        let due = |k: &usize| {
            let c = &self.craft[*k];
            let Some((to, _)) = c.away else { return false };
            let comes = to == id || (to == u32::MAX && Some(c.base) == base);
            comes && self.fights(def, *k) && self.hours_to_go(def, *k) < left
        };
        let coming = (0..self.craft.len()).any(|k| due(&k));
        let busy = events.iter().any(|e| matches!(e, Event::Battle { .. }));
        if !coming && !busy {
            self.muster(def, id);
            if !self.battle_party(def, id).is_empty() {
                events.push(Event::Battle { contact: id });
                return true;
            }
        }
        if first {
            let name = self.contact(id).map(|c| def.raids[c.raid].name.clone()).unwrap_or_default();
            let text = format!("{name}: at {}, and will strike in {:.0} hours", self.aim(def, id), left.ceil());
            self.notice(text, NoticeKind::Contact, events);
        }
        true
    }

    /// Everyone who can joins the fight against the raiders `id` at the base they attack: the
    /// craft in its hangar, and those less than an hour from home.
    fn muster(&mut self, def: &StrategyDef, id: u32) {
        let Some(c) = self.contact(id) else { return };
        let (Some(b), at) = (c.target_base, c.pos) else { return };
        let joins = |k: &usize| {
            let c = &self.craft[*k];
            let near = match c.away {
                None => true,
                Some((to, _)) => to == u32::MAX && self.hours_to_go(def, *k) <= 1.0,
            };
            c.base == b && near && self.fights(def, *k)
        };
        let list: Vec<usize> = (0..self.craft.len()).filter(joins).collect();
        let led = self.sent_to(id).iter().any(|&k| self.craft[k].leads);
        for (n, &k) in list.iter().enumerate() {
            let c = &mut self.craft[k];
            // (Those on their way keep the fuel they have; the others start with full tanks.)
            if c.away.is_none() {
                c.fuel = None;
            }
            (c.away, c.patrol, c.leads) = (Some((id, at)), None, !led && n == 0);
            c.route.clear();
        }
    }

    /// Craft `k` is home. Raiders at its base keep it from landing: it has to fight.
    pub(super) fn land(&mut self, def: &StrategyDef, k: usize, events: &mut Vec<Event>) {
        let b = self.craft[k].base;
        let busy = events.iter().any(|e| matches!(e, Event::Battle { .. }));
        let raiders = self.besieger(b).filter(|&id| self.fights(def, k) && !self.fighting(id));
        let Some(id) = raiders else {
            self.craft[k].away = None;
            self.reload(def, k);
            return;
        };
        self.craft[k].away = Some((id, self.base_pos(b)));
        self.muster(def, id);
        if !busy {
            events.push(Event::Battle { contact: id });
        }
    }

    /// Something the player should know after a battle: in the message log and on the map.
    fn report_raid(&mut self, text: String) {
        self.log(text.clone());
        self.notices.push(text);
    }

    /// A battle with contact `id` is over, fought by craft of which the fastest makes `fastest`:
    /// what is left of the raiders goes on.
    pub(super) fn fly_on(&mut self, def: &StrategyDef, id: u32, result: &str, fastest: f32) {
        let left = std::mem::take(&mut self.enemies_left);
        if self.bound(def, id).is_none() {
            return;
        }
        if matches!(result, "win" | "draw") {
            if result == "win" && !self.at_target(id) {
                let name = self.contact(id).map(|c| def.raids[c.raid].name.clone()).unwrap_or_default();
                let text = format!("{name}: stopped before reaching {}", self.aim(def, id));
                self.report_raid(text);
            }
            self.chases.retain(|x| x.contact != id);
            return;
        }
        // The last of them fell, though the battle was not won (the player was shot down).
        if left.as_ref().is_some_and(|l| l.is_empty()) {
            self.contacts.retain(|c| c.id != id);
            self.report_raid("None of the raiders is left".into());
            return;
        }
        let (here, prey, now) = (self.at_target(id), self.prey_of(id).is_some(), self.hours);
        let x = self.chase_mut(id);
        x.band = left.or(x.band.take());
        x.next_try = None;
        if here {
            // Nobody stands between them and the base any more.
            x.until = (!prey).then_some(now);
            return;
        }
        self.outrun(def, id, fastest);
        self.report_raid(format!("The raiders fly on to {}", self.aim(def, id)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    /// A campaign whose one raid makes for the first base, 1,000 units away at 100 an hour.
    /// `catch` and `chase` are the two chances, so that a test decides what happens.
    fn raid(catch: f32, chase: f32) -> (StrategyDef, Campaign) {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let mut d = d.unwrap();
        d.pursuit = Some(Pursuit { catch, chase, pace: 1.05, alarm: 1.0, siege: 4.0 });
        let mut band = d.raids[0].clone();
        (band.chance, band.speed, band.strikes) = (0.0, 100.0, true);
        band.en_route = Some("open_space".into());
        d.raids = vec![band];
        let mut c = Campaign::new(&d, 0, 5);
        let home = c.base_pos(0);
        c.contacts.push(Contact {
            id: 77,
            raid: 0,
            pos: [home[0] + 1000.0, home[1]],
            dest: home,
            target_base: Some(0),
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        });
        (d, c)
    }

    fn at(c: &mut Campaign, pos: [f32; 2]) {
        c.contacts[0].pos = pos;
    }

    #[test]
    fn met_on_the_way_it_fights_in_open_space_and_at_the_base_over_the_base() {
        let (d, mut c) = raid(1.0, 0.0);
        assert!(c.on_its_way(&d, 77));
        assert_eq!(c.battle_mission(&d, 77).as_deref(), Some("open_space"));
        let home = c.base_pos(0);
        at(&mut c, home);
        assert!(!c.on_its_way(&d, 77) && c.at_target(77));
        assert_ne!(c.battle_mission(&d, 77).as_deref(), Some("open_space"));
    }

    #[test]
    fn raiders_that_are_not_caught_run_faster_than_the_craft_behind() {
        let (d, mut c) = raid(0.0, 0.0);
        c.craft[0].away = Some((77, c.contacts[0].pos));
        let mut events = Vec::new();
        assert!(!c.engages(&d, 77, &mut events), "it breaks through");
        let own = c.fastest(&d, &[0]);
        assert!(c.contact_speed(&d, &c.contacts[0]) > own);
        assert!(!c.engages(&d, 77, &mut events), "and there is no second first meeting");
        assert!(!events.iter().any(|e| matches!(e, Event::Battle { .. })));
    }

    #[test]
    fn craft_close_behind_may_still_catch_them() {
        for (chase, battle) in [(0.0, false), (1.0, true)] {
            let (d, mut c) = raid(0.0, chase);
            c.craft[0].away = Some((77, c.contacts[0].pos));
            c.engages(&d, 77, &mut Vec::new());
            c.hours += 1.5;
            let mut events = Vec::new();
            c.press_chase(&d, &mut events);
            assert_eq!(events.iter().any(|e| matches!(e, Event::Battle { contact: 77 })), battle);
        }
    }

    #[test]
    fn survivors_of_a_lost_battle_fly_on_as_they_are() {
        for result in ["lose", "retreat"] {
            let (d, mut c) = raid(1.0, 0.0);
            let left = vec![("saucer".to_string(), 0.4)];
            c.enemies_left = Some(left.clone());
            c.battle_result(&d, 77, result, &[], 1);
            assert_eq!(c.band_of(77), Some(left.as_slice()), "{result}");
            assert!(c.on_its_way(&d, 77));
        }
        // None left: the raid is over, whoever was shot down.
        let (d, mut c) = raid(1.0, 0.0);
        c.enemies_left = Some(Vec::new());
        c.battle_result(&d, 77, "lose", &[], 3);
        assert!(c.contacts.iter().all(|k| k.id != 77));
    }

    #[test]
    fn they_wait_at_the_base_and_a_craft_coming_home_has_to_fight() {
        let (d, mut c) = raid(0.0, 0.0);
        let home = c.base_pos(0);
        at(&mut c, home);
        // The only craft that could fight is on its way home, two hours out.
        let far = c.craft_speed(&d, 0) * 2.0;
        for k in 1..c.craft.len() {
            c.pilots.iter_mut().filter(|p| p.craft == Some(k)).for_each(|p| p.craft = None);
        }
        assert!(c.fights(&d, 0), "the sample's first craft has a pilot");
        c.craft[0].away = Some((u32::MAX, [home[0] + far, home[1]]));
        let mut events = Vec::new();
        assert!(c.besiege(&d, 77, &mut events), "no strike yet");
        assert!(c.siege_of(77).is_some_and(|(b, h)| b == 0 && h > 3.9));
        assert!(!events.iter().any(|e| matches!(e, Event::Battle { .. })), "its craft is due in time");
        let mut events = Vec::new();
        c.land(&d, 0, &mut events);
        assert!(events.iter().any(|e| matches!(e, Event::Battle { contact: 77 })));
        assert_eq!(c.sent_to(77), [0]);
        // Breaking off leaves the base to them.
        c.battle_result(&d, 77, "retreat", &[], 0);
        assert!(!c.besiege(&d, 77, &mut Vec::new()), "now they strike");
    }

    #[test]
    fn without_the_key_nothing_changes() {
        let (mut d, mut c) = raid(0.0, 0.0);
        d.pursuit = None;
        assert!(c.engages(&d, 77, &mut Vec::new()), "every meeting is a battle");
        assert!(!c.on_its_way(&d, 77) && !c.besiege(&d, 77, &mut Vec::new()));
        assert_ne!(c.battle_mission(&d, 77).as_deref(), Some("open_space"));
    }

    #[test]
    fn the_player_is_warned_once_that_they_are_close() {
        let (d, mut c) = raid(0.0, 0.0);
        let home = c.base_pos(0);
        let mut events = Vec::new();
        c.press_chase(&d, &mut events);
        assert!(events.is_empty(), "ten hours out");
        at(&mut c, [home[0] + 50.0, home[1]]);
        c.press_chase(&d, &mut events);
        let n = events.len();
        assert!(n > 0);
        c.press_chase(&d, &mut events);
        assert_eq!(events.len(), n);
    }

    #[test]
    fn a_chase_is_saved() {
        let (d, mut c) = raid(0.0, 0.0);
        c.chases = vec![Chase {
            contact: 77,
            speed: Some(945.0),
            next_try: Some(12.0),
            until: Some(20.0),
            warned: true,
            band: Some(vec![("saucer".into(), 0.5)]),
        }];
        let text = crate::campaign::save::write(&c, &d, "sample", &[]);
        assert_eq!(crate::campaign::save::read(&text, &d, &[]).unwrap().chases, c.chases);
    }

    /// The default campaign's battles over a base, against what is left of a raid.
    #[test]
    fn a_band_replaces_the_missions_own_raiders() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            campaign: Some("default".into()),
            ..Default::default()
        })
        .unwrap();
        // (Its rules are read from its files: `raid` above sets them by hand.)
        let def = content.rules.strategy.as_ref().unwrap();
        assert!(def.pursuit.as_ref().is_some_and(|p| p.catch > 0.0 && p.catch < 0.5 && p.siege > 0.0));
        assert!(def.raids.iter().any(|r| r.id == "saucer_raid" && r.en_route.is_some()));
        let band = vec![("raider_saucer".to_string(), 0.5), ("scout_saucer".to_string(), 1.0)];
        for id in ["defend_station", "colony_defence", "pirate_strike", "pirate_siege", "intercept_raiders"] {
            let m = content.rules.missions.iter().find(|m| m.id == id).expect(id).with_band(&band);
            let enemies = m.roles.iter().filter(|r| r.ai == crate::content::scenario::AiRole::Enemy && !r.protect);
            let sizes: Vec<u32> = enemies.clone().map(|r| r.count.1).collect();
            assert_eq!(sizes.iter().sum::<u32>(), 2, "{id}: {sizes:?}");
            assert!(enemies.into_iter().any(|r| r.hulls == [0.5, 1.0]), "{id}");
            assert!(m.waves.is_empty(), "{id}: nobody else comes");
        }
    }
}
