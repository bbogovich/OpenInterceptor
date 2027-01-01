//! One slice of campaign time: [`Campaign::advance`] calls [`Campaign::step`] here, which
//! runs the parts of the game one after another, each in a method of its own.
//!
//! It is a child module of `campaign`, so these methods may use the private parts of
//! [`Campaign`]: in Rust, privacy lets a module's children see what the module sees.
//! **Their order matters:** the campaign is seeded and deterministic, so moving a call
//! changes which random number each part gets.

use super::lanes::Pursuit;
use super::reports::Landed;
use super::*;

impl Campaign {
    /// One slice of at most an hour: every part of the campaign in its fixed order (the
    /// order of the random rolls and messages makes the game repeatable).
    pub(super) fn step(&mut self, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
        self.hours += dt;
        let now = self.hours;
        self.finish_construction(def, now, dt, events);
        self.advance_research(def, now, dt, events);
        self.repair_hulls(def, now, dt);
        self.run_production(def, dt);
        self.receive_deliveries(def, now, events);
        // The outposts' freighters load what is queued (RQ-S-21).
        self.load_freighters(def);
        self.pay_flows(def, now);
        self.train_pilots(def, dt);
        self.heal_pilots(def, dt);
        self.fight_offscreen(def, now, events);
        self.mend_craft(def, dt);
        self.end_month(def, now, events);
        self.end_week(def, events);
        self.end_sick_leave(def, now);
        self.restock_ships(def, events);
        self.move_ships(def, dt, events);
        self.follow_ships(def);
        // The rival's bases and outposts (`alien_bases:`): its planner sends the raids it
        // names, so their own schedules do not roll.
        aliens::step(self, def, events);
        self.launch_raids(def, now);
        visitors::step(self, def, dt, events);
        let (arrived, fought) = self.move_contacts(def, dt);
        self.detect_contacts(def, events);
        self.reveal(def);
        self.leave_stays(def, events);
        self.fly_interceptions(def, dt, &fought, events);
        self.spring_ambush(def, dt, events);
        self.press_chase(def, events);
        self.burn_fuel(def, dt, events);
        for id in arrived {
            if events.contains(&Event::Battle { contact: id }) {
                continue;
            }
            if self.brings_story(def, id, events) {
                continue;
            }
            if !self.besiege(def, id, events) {
                self.unopposed(def, id, events);
            }
        }
        logistics::step(self, def, dt, events);
        self.step_colonies(def, dt, events);
        self.step_probes(def, dt, events);
        self.chart_lanes(def, events);
        story::step(self, def, dt, events);
        super::relations::step(self, def, dt, events);
        // (Last, so that the diary has everything this slice did.)
        self.record_standings(def);
    }

    /// A flight that brings a chapter with it (`raids.<id>.fires`) has arrived: it leaves the map,
    /// and the event fires, unless it has already.
    fn brings_story(&mut self, def: &StrategyDef, id: u32, events: &mut Vec<Event>) -> bool {
        let raid = self.contacts.iter().find(|c| c.id == id).map(|c| &def.raids[c.raid]);
        let Some(event) = raid.and_then(|r| r.fires.as_ref()) else { return false };
        let e = def.story.events.iter().position(|x| x.id == *event);
        self.contacts.retain(|c| c.id != id);
        if let Some(e) = e.filter(|&e| self.story.fired[e] == 0) {
            story::fire(self, def, e, events);
        }
        true
    }

    /// Logs `text` and hands it to the player as a notice of this `kind`.
    pub(super) fn notice(&mut self, text: String, kind: NoticeKind, events: &mut Vec<Event>) {
        self.log(text.clone());
        events.push(Event::Notice(text, kind));
    }

    /// Announces the modules and bases whose building ended in this slice.
    fn finish_construction(&mut self, def: &StrategyDef, now: f64, dt: f64, events: &mut Vec<Event>) {
        // Construction finished.
        let boxed = def.reports.as_ref().is_some_and(|r| r.modules.is_some());
        let mut built = Vec::new();
        for b in 0..self.bases.len() {
            // An upgrade that is done takes the old module's place.
            for m in &mut self.bases[b].modules {
                if let Some((to, at)) = m.upgrade.filter(|(_, at)| *at <= now) {
                    // (Finished in this slice, so that it is announced with the others.)
                    (m.module, m.ready_at, m.upgrade) = (to, at.max(now - dt * 0.5), None);
                }
            }
            let done: Vec<String> = self.bases[b]
                .modules
                .iter()
                .chain(&self.bases[b].parts)
                .filter(|m| m.ready_at > now - dt && m.ready_at <= now)
                .map(|m| def.modules[m.module].name.clone())
                .collect();
            for d in &done {
                let t = format!("{}: {d} is complete", self.bases[b].name);
                match boxed {
                    true => self.log(t),
                    false => self.notice(t, NoticeKind::ModuleBuilt, events),
                }
            }
            if !done.is_empty() {
                built.push((self.bases[b].name.clone(), done));
            }
            if self.bases[b].ready_at > now - dt && self.bases[b].ready_at <= now {
                let done = if self.bases[b].ship.is_some() { "has arrived" } else { "is complete" };
                let t = format!("{} {done}", self.bases[b].name);
                self.notice(t, NoticeKind::BaseBuilt, events);
            }
        }
        // One report for them all, where the campaign has one.
        if !built.is_empty() {
            events.extend(self.modules_report(def, &built).map(Event::Report));
        }
    }

    /// Advances every base's research; a topic that reaches its size is learnt.
    fn advance_research(&mut self, def: &StrategyDef, now: f64, dt: f64, events: &mut Vec<Event>) {
        // Research: each base works on its topics at its rate.
        for b in 0..self.bases.len() {
            if self.bases[b].ready_at > now {
                continue;
            }
            if !self.bases[b].studies.is_empty() {
                self.settle_labs(def, b);
                let rate = self.research_rate(def, b);
                // (Worked out before any of it is done: a finished topic leaves the list.)
                let topics = self.bases[b].studies.iter().map(|s| s.topic);
                let work: Vec<(usize, f32)> = topics.map(|t| (t, self.lab_rate(def, b, t, rate))).collect();
                for (t, rate) in work {
                    self.study_topic(def, t, rate * dt as f32, events);
                }
            }
            for s in 0..def.research_model.slots.len() {
                if let Some(t) = self.bases[b].slot(s) {
                    let rate = self.slot_rate(def, b, s);
                    self.study_topic(def, t, rate * dt as f32, events);
                }
            }
        }
    }

    /// `work` units more on topic `t`; one that reaches its size is learnt.
    fn study_topic(&mut self, def: &StrategyDef, t: usize, work: f32, events: &mut Vec<Event>) {
        self.progress[t] += work;
        if self.progress[t] < def.research[t].size {
            return;
        }
        if def.research[t].repeat {
            self.answered(def, t, events);
        } else if !self.known[t] {
            self.learn(t);
            self.use_up(def, t);
            self.apply_actions(def, &def.research[t].actions, events);
            self.research_score(def, t);
            let text = format!("Research complete: {}", def.research[t].name);
            match self.research_report(def, t) {
                Some(r) => {
                    self.log(text);
                    events.push(Event::Report(r));
                }
                None => {
                    self.notice(text, NoticeKind::ResearchComplete, events);
                    events.push(Event::Learnt { topic: t, entry: None });
                }
            }
        }
    }

    /// Mends the hulls of damaged bases.
    fn repair_hulls(&mut self, def: &StrategyDef, now: f64, dt: f64) {
        // Hull repair (RQ-S-16, README §3.2): `per_minute` points a game minute, at least
        // `min_step` a step, times each working `boost` module's factor, up to the hull.
        for b in 0..self.bases.len() {
            let bt = &def.base_types[self.bases[b].base_type];
            if bt.hull <= 0.0 || self.bases[b].hull >= bt.hull || self.bases[b].ready_at > now {
                continue;
            }
            let boost: f32 = bt
                .repair_boost
                .iter()
                .filter(|(m, _)| self.bases[b].modules.iter().any(|x| def.modules[x.module].id == *m && x.working(now)))
                .map(|(_, f)| *f)
                .product();
            let gain = (dt as f32 * 60.0 * bt.repair_per_minute).max(bt.repair_min_step) * boost;
            self.bases[b].hull = (self.bases[b].hull + gain).min(bt.hull);
        }
    }

    /// Takes in the deliveries that are due: some are lost, and some wait for room.
    pub(super) fn receive_deliveries(&mut self, def: &StrategyDef, now: f64, events: &mut Vec<Event>) {
        // Deliveries.
        let (arrived, waiting): (Vec<Delivery>, Vec<Delivery>) =
            std::mem::take(&mut self.deliveries).into_iter().partition(|d| d.arrive_at <= now);
        self.deliveries = waiting;
        // What is taken in now, for the announcement. (What had to wait for room was announced
        // then, and only goes into the log when it is stored.)
        let mut landed: Vec<Landed> = Vec::new();
        for mut d in arrived {
            // A delivery may be lost on the way (`economy.delivery_loss`), paid for all
            // the same. (Rolled once: a delivery held for room has already arrived.)
            if !d.held && def.delivery_loss > 0.0 && self.roll() < def.delivery_loss {
                let what = self.product_name(def, d.product);
                // A pilot lost on the way is lost for good.
                if let Product::Pilot(p) = d.product {
                    if let Some(x) = self.pilots.get_mut(p) {
                        x.state = PilotState::Dead;
                    }
                }
                self.notice(
                    format!("A delivery of {} x {what} to {} was lost", d.count, self.bases[d.base].name),
                    NoticeKind::Delivery,
                    events,
                );
                continue;
            }
            // Items take room in the store (R-STR-004): what fits is stored, the rest waits
            // at the base (announced once) and is tried again each hour.
            if let Product::Item(i) = d.product {
                let free = self.store_free(def, d.base);
                let fits = if def.items[i].size > 0.0 {
                    ((free + 1e-3) / def.items[i].size).floor().clamp(0.0, d.count as f32) as u32
                } else {
                    d.count
                };
                if fits < d.count {
                    if fits > 0 {
                        self.receive(def, d.base, d.product, fits);
                        if !d.held {
                            landed.push(Landed { base: d.base, from: d.from, product: d.product, count: fits });
                        }
                    }
                    d.count -= fits;
                    if def.shipments.as_ref().is_some_and(|s| s.refund_no_room) {
                        let refund = def.items[i].cost as f64 * d.count as f64;
                        self.money += refund;
                        let t = format!(
                            "{}: no room in store for {} x {}; returned, {refund:.0} refunded",
                            self.bases[d.base].name, d.count, def.items[i].name
                        );
                        self.notice(t, NoticeKind::Delivery, events);
                        continue;
                    }
                    d.arrive_at = now + 1.0;
                    if !d.held {
                        d.held = true;
                        let t = format!(
                            "{}: no room in store for {} x {}; it waits until there is",
                            self.bases[d.base].name, d.count, def.items[i].name
                        );
                        self.notice(t, NoticeKind::Delivery, events);
                    }
                    self.deliveries.push(d);
                    continue;
                }
            }
            // A ship with no bay free is sent back and refunded (RQ-S-19, README §2.6).
            // One built from components was never paid for: it waits at the works instead.
            if let (Product::Hull(h), true) = (d.product, def.shipments.is_some()) {
                let craft_here = self.craft.iter().filter(|c| c.base == d.base).count() as u32;
                let room = self.hangar(def, d.base).saturating_sub(craft_here);
                if room < d.count && d.from_parts {
                    d.arrive_at = now + 1.0;
                    if !d.held {
                        d.held = true;
                        let what = def.hulls[h].name.clone();
                        let t =
                            format!("{}: no hangar bay for {what}; it waits until there is", self.bases[d.base].name);
                        self.notice(t, NoticeKind::Delivery, events);
                    }
                    self.deliveries.push(d);
                    continue;
                }
                if room < d.count {
                    let back = d.count - room;
                    let refund = self.hull_price(def, h) * back as f64;
                    self.money += refund;
                    let t = format!(
                        "{}: no hangar bay for {back} x {}; returned, {refund:.0} refunded",
                        self.bases[d.base].name,
                        def.hulls[h].name.clone()
                    );
                    self.notice(t, NoticeKind::Delivery, events);
                    d.count = room;
                    if room == 0 {
                        continue;
                    }
                }
            }
            self.receive(def, d.base, d.product, d.count);
            if !d.held {
                landed.push(Landed { base: d.base, from: d.from, product: d.product, count: d.count });
            }
        }
        self.announce_cargo(def, &landed, events);
    }

    /// Announces what arrived, freighter by freighter: in the campaign's report
    /// (`reports.cargo`), else in a plain notice.
    fn announce_cargo(&self, def: &StrategyDef, landed: &[Landed], events: &mut Vec<Event>) {
        let mut loads: Vec<Vec<Landed>> = Vec::new();
        for l in landed {
            let same = |x: &&mut Vec<Landed>| x[0].base == l.base && x[0].from == l.from;
            let Some(load) = loads.iter_mut().find(same) else {
                loads.push(vec![*l]);
                continue;
            };
            // The works send their output one by one: the same thing is one line.
            match load.iter_mut().find(|x| x.product == l.product) {
                Some(x) => x.count += l.count,
                None => load.push(*l),
            }
        }
        for load in loads {
            events.push(match self.cargo_report(def, &load) {
                Some(r) => Event::Report(r),
                None => {
                    let what: Vec<String> = load
                        .iter()
                        .map(|l| match l.product {
                            Product::Pilot(_) => self.product_name(def, l.product),
                            _ => format!("{} x {}", l.count, self.product_name(def, l.product)),
                        })
                        .collect();
                    let t = format!("{}: {} arrived", self.bases[load[0].base].name, what.join(", "));
                    Event::Notice(t, NoticeKind::Delivery)
                }
            });
        }
    }

    /// Books the recurring incomes and expenses that are due.
    fn pay_flows(&mut self, def: &StrategyDef, now: f64) {
        // Incomes and expenses.
        for k in 0..self.next_flow.len() {
            if now >= self.next_flow[k] {
                let (flow, sign) = if k < def.incomes.len() {
                    (&def.incomes[k], 1.0)
                } else {
                    (&def.expenses[k - def.incomes.len()], -1.0)
                };
                self.next_flow[k] += flow.every as f64;
                if !self.holds(def, flow.when.as_ref()) {
                    continue;
                }
                let amount = self.eval(def, &flow.amount, None) as f64 * sign;
                self.money += amount;
                if amount >= 0.0 {
                    self.this_month.income += amount;
                } else {
                    self.this_month.spent -= amount;
                }
                self.log(format!("{}: {:+.0}", flow.name, amount));
            }
        }
    }

    /// Trains the pilots set to train, by the simple rule and by the original's.
    fn train_pilots(&mut self, def: &StrategyDef, dt: f64) {
        // Training: each ready pilot in training gains a little each hour, and pays.
        if let Some(r) = def.pilots.as_ref().filter(|r| r.train_gain > 0.0) {
            let day = (dt / 24.0) as f32;
            let mut paid = 0.0;
            for p in self.pilots.iter_mut().filter(|p| p.training && p.state == PilotState::Ready) {
                for (k, v) in p.stats.iter_mut().enumerate() {
                    let max = r.stats.get(k).map_or(f32::MAX, |(_, mm)| mm[1]);
                    *v = (*v + r.train_gain * day).min(max);
                }
                paid += r.train_cost * day;
            }
            self.money -= paid as f64;
        }
        // The original's training (`pilots.training.every`): up to the bases' capacity of
        // trainees, each gains in its stats every period.
        if let Some((r, t)) = def.pilots.as_ref().and_then(|r| r.training.as_ref().map(|t| (r, t))) {
            let room = match &t.capacity {
                Some(e) => (0..self.bases.len()).map(|b| self.effect(def, b, e)).sum::<f32>() as usize,
                None => usize::MAX,
            };
            let index = |name: &str| r.stats.iter().position(|(n, _)| n == name);
            let mut count = 0;
            let mut dropped = Vec::new();
            for p in self.pilots.iter_mut().filter(|p| p.training && p.state == PilotState::Ready) {
                count += 1;
                if count > room {
                    p.training = false;
                    dropped.push(p.name.clone());
                    continue;
                }
                p.trained += dt as f32;
                while p.trained >= t.every {
                    p.trained -= t.every;
                    let scale = t.scale_by.as_deref().and_then(index).map_or(100.0, |k| p.stats[k]);
                    for stat in &t.stats {
                        if let Some(k) = index(stat) {
                            let v = p.stats[k];
                            p.stats[k] = (v + (scale / 100.0 * v * t.factor + t.add).trunc()).min(r.ceiling(k));
                        }
                    }
                }
            }
            for name in dropped {
                self.log(format!("{name} left training: no room"));
            }
        }
    }

    /// Heals hurt pilots and returns the fit ones to duty.
    fn heal_pilots(&mut self, def: &StrategyDef, dt: f64) {
        // Pilot health (`pilots.health`): healing, faster in a medical bay while it has
        // room; a pilot back over `fly_from` of the maximum flies again.
        if let Some(h) = def.pilots.as_ref().and_then(|r| r.health.as_ref()) {
            let mut beds = match &h.medical {
                Some(e) => (0..self.bases.len()).map(|b| self.effect(def, b, e)).sum::<f32>() as usize,
                None => 0,
            };
            let day = (dt / 24.0) as f32;
            for p in self.pilots.iter_mut().filter(|p| p.state != PilotState::Dead && p.health < p.max_health) {
                let rate = if beds > 0 {
                    beds -= 1;
                    h.in_medical
                } else {
                    h.per_day
                };
                p.health = (p.health + rate * day).min(p.max_health);
                if matches!(p.state, PilotState::Injured(_)) && p.health >= h.fly_from * p.max_health {
                    p.state = PilotState::Ready;
                }
            }
        }
    }

    /// Fights the rounds of the off-screen battles that are due.
    fn fight_offscreen(&mut self, def: &StrategyDef, now: f64, events: &mut Vec<Event>) {
        // Off-screen battles: rounds due by now; a finished one hands its result back.
        if let Some(ar) = def.auto_resolve.as_ref() {
            let mut k = 0;
            while k < self.offscreen.len() {
                let mut o = self.offscreen[k].clone();
                let was = o.station_state();
                let mut rng = self.rng;
                let done = o.step(ar, now, &mut || next_random(&mut rng));
                self.rng = rng;
                match done {
                    Some(out) => {
                        self.offscreen.remove(k);
                        self.offscreen_rounds(def, &o);
                        self.offscreen_result(def, out, events);
                    }
                    None => {
                        let state = o.station_state();
                        let told = (state > was).then(|| self.station_told(def, o.contact, state)).flatten();
                        self.offscreen[k] = o;
                        if let Some(text) = told {
                            self.notice(text, NoticeKind::Damage, events);
                        }
                        k += 1;
                    }
                }
            }
        }
    }

    /// Mends the battle damage of craft at home.
    fn mend_craft(&mut self, def: &StrategyDef, dt: f64) {
        // Battle damage on craft at home mends a little every hour (`craft_damage`).
        if let Some(cd) = def.craft_damage {
            let mend = cd.repair_per_day * (dt / 24.0) as f32;
            for c in self.craft.iter_mut().filter(|c| c.away.is_none()) {
                c.mend_parts(mend);
                if let Some(v) = c.condition.as_mut() {
                    // (`[hull, shield fore, aft, armour fore, aft]`: some campaigns only mend the
                    // hull by the hour and make the rest good on landing.)
                    if cd.banks_on_landing {
                        v[1..].fill(1.0);
                    }
                    v.iter_mut().for_each(|x| *x = (*x + mend).min(1.0));
                    if v.iter().all(|x| *x >= 1.0) {
                        c.condition = None;
                    }
                }
            }
        }
    }

    /// Closes the month when it is over: costs, outposts, evaluation, report, recruits.
    fn end_month(&mut self, def: &StrategyDef, now: f64, events: &mut Vec<Event>) {
        // The month: maintenance, upkeep and salaries; the report; new recruits.
        if now >= self.next_month {
            self.next_month = Self::month_after(def, self.next_month);
            let maintenance: f32 = self
                .bases
                .iter()
                .flat_map(|b| &b.modules)
                .filter(|m| !m.wrecked)
                .map(|m| def.modules[m.module].maintenance)
                .sum();
            let ships: f32 = (0..self.bases.len()).filter_map(|b| self.capital(def, b)).map(|c| c.upkeep).sum();
            let ships = ships + self.haulage_upkeep(def);
            let upkeep: f32 = self.craft.iter().map(|c| def.hulls[c.hull].upkeep).sum::<f32>() + ships;
            let salaries: f32 =
                self.pilots.iter().filter(|p| p.state != PilotState::Dead).map(|p| Self::salary(def, p)).sum();
            let total = (maintenance + upkeep + salaries) as f64;
            self.money -= total;
            // (What the month's report says of the outposts, before the month changes them.)
            let (payments, before) = (self.outpost_payments(def), self.outposts.iter().map(|o| o.system).collect());
            // The outposts: their income, the funding drift, withdrawals and growth.
            let (_, outposts) = self.outpost_month(def);
            // The month's record for the reports.
            self.this_month.spent += total;
            self.this_month.maintenance = total;
            self.this_month.balance = self.money;
            self.this_month.score = self.month_score;
            self.history.push(std::mem::take(&mut self.this_month));
            // The evaluation: the first rating whose condition holds (it may cut funding).
            let (mut rating, mut rated) = (String::new(), String::new());
            if let Some(k) = (0..def.evaluations.len()).find(|&k| self.holds(def, def.evaluations[k].when.as_ref())) {
                rated = def.evaluations[k].rating.clone();
                rating = format!("; rated {rated}");
                let actions = def.evaluations[k].actions.clone();
                self.apply_actions(def, &actions, events);
            }
            let (maintenance, upkeep, salaries) =
                (shown(maintenance as f64), shown(upkeep as f64), shown(salaries as f64));
            let t = format!(
                "Monthly report: score {:+.0} this month ({:.0} in all); costs {:.0} (modules {maintenance:.0}, craft {upkeep:.0}, salaries {salaries:.0}){outposts}; funds {:.0}{rating}",
                shown(self.month_score),
                shown(self.score),
                shown(total),
                shown(self.money)
            );
            let month = reports::Month { month_score: self.month_score, costs: total, payments, before, rating: rated };
            let report = self.month_report(def, &month);
            self.month_score = 0.0;
            self.refresh_recruits(def);
            self.log_as(MessageKind::Monthly, t.clone());
            events.push(match report {
                Some(r) => Event::Report(r),
                None => Event::Notice(t, NoticeKind::Report),
            });
        }
    }

    /// Returns to duty the injured pilots whose days off are over.
    fn end_sick_leave(&mut self, def: &StrategyDef, now: f64) {
        // Pilots heal (with `pilots.health`, by their health above; one who ejected unhurt
        // has only the days off).
        let by_health = def.pilots.as_ref().is_some_and(|r| r.health.is_some());
        for p in self.pilots.iter_mut().filter(|p| !by_health || p.health >= p.max_health) {
            if let PilotState::Injured(until) = p.state {
                if now >= until {
                    p.state = PilotState::Ready;
                }
            }
        }
    }

    /// Rolls the raids that are due and launches those that come.
    fn launch_raids(&mut self, def: &StrategyDef, now: f64) {
        self.settle_raids(def);
        if def.tempo.is_some() {
            return self.follow_tempo(def);
        }
        // Raids: roll, and launch a contact from the map's edge towards a target.
        for r in 0..def.raids.len() {
            if now < self.next_raid[r] {
                continue;
            }
            self.next_raid[r] += def.raids[r].every as f64;
            if planned_raid(def, &def.raids[r].id) {
                continue;
            }
            let raid = &def.raids[r];
            // The rival's aggression scales every raid; a faction no longer hostile stops, or comes
            // less often.
            let share = self.raid_share(def, &raid.faction, false);
            let chance = raid.chance * self.story.aggression * share;
            if self.bases.is_empty()
                || share <= 0.0
                || !self.holds(def, raid.requires.as_ref())
                || !self.may_come(&raid.id, raid.after.as_ref())
                || !self.has_a_target(def, raid)
                || self.roll() >= chance
            {
                continue;
            }
            self.launch(def, r);
        }
    }

    /// Moves the contacts along. Returns those that reached their target, and those
    /// held in an off-screen battle (which did not move).
    fn move_contacts(&mut self, def: &StrategyDef, dt: f64) -> (Vec<u32>, Vec<u32>) {
        // Contacts move; sensors find them; unopposed arrivals hit their targets.
        let mut arrived = Vec::new();
        let fought: Vec<u32> = self.offscreen.iter().map(|o| o.contact).collect();
        // (Visitors have courses of their own.)
        let tours: Vec<u32> = self.visitors.tours.iter().map(|t| t.contact).collect();
        let moves = |c: &Contact| !fought.contains(&c.id) && c.leaves_at.is_none() && !tours.contains(&c.id);
        let speeds: Vec<f32> = self.contacts.iter().map(|c| self.contact_speed(def, c)).collect();
        for (c, speed) in self.contacts.iter_mut().zip(speeds).filter(|(c, _)| moves(c)) {
            let step = speed * dt as f32;
            match c.route.first().copied() {
                Some(next) => {
                    if travel(&mut c.pos, next, step) {
                        c.route.remove(0);
                    }
                }
                None => {
                    if travel(&mut c.pos, c.dest, step) {
                        arrived.push(c.id);
                    }
                }
            }
        }
        (arrived, fought)
    }

    /// Whether contact `id` was lost to the sensors before.
    pub fn reacquired(&self, id: u32) -> bool {
        self.tracked.get(&id).is_some_and(|lost| *lost > 0)
    }

    /// Contacts the sensors found and no sensor reaches any more are lost again
    /// (`maps.<id>.lose_contacts`). A squadron after one flies on to where it was last seen
    /// and asks for orders. What was never found by sensors (a place under attack, a raid
    /// everyone knows of) is not lost either.
    fn lose_contacts(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        if !def.map.lose_contacts {
            return;
        }
        let contacts = &self.contacts;
        self.tracked.retain(|id, _| contacts.iter().any(|c| c.id == *id));
        for k in 0..self.contacts.len() {
            let (id, pos, seen) = (self.contacts[k].id, self.contacts[k].pos, self.contacts[k].detected);
            if !seen || !self.tracked.contains_key(&id) || self.fighting(id) || self.sensed(def, pos) {
                continue;
            }
            self.contacts[k].detected = false;
            *self.tracked.entry(id).or_insert(0) += 1;
            let after: Vec<usize> =
                (0..self.craft.len()).filter(|&j| self.craft[j].away.is_some_and(|(to, _)| to == id)).collect();
            let Some(&lead) = after.first() else { continue };
            let flight = self.new_flight();
            for j in after {
                self.turn(def, j, flight, pos);
                self.craft[j].patrol = Some(pos);
            }
            events.push(Event::Lost { contact: id, craft: lead });
        }
    }

    /// Whether any sensor of the player's reaches the point `pos`.
    fn sensed(&self, def: &StrategyDef, pos: [f32; 2]) -> bool {
        (0..self.bases.len()).any(|b| distance(self.base_pos(b), pos) <= self.sensor_range(def, b))
            || self.probe_sees(def, pos)
            || self.craft_see(def, pos)
            || self.outpost_sees(def, pos)
    }

    /// Lets the bases' sensors find new contacts, which may turn on the base that saw them.
    pub(super) fn detect_contacts(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        self.lose_contacts(def, events);
        for k in 0..self.contacts.len() {
            if self.contacts[k].detected || self.out_of_sight(def, &self.contacts[k]) {
                continue;
            }
            let pos = self.contacts[k].pos;
            let seer = (0..self.bases.len()).find(|&b| distance(self.base_pos(b), pos) <= self.sensor_range(def, b));
            if seer.is_some() || self.probe_sees(def, pos) || self.craft_see(def, pos) || self.outpost_sees(def, pos) {
                self.contacts[k].detected = true;
                // One that had been lost is only told of again.
                let id = self.contacts[k].id;
                if self.reacquired(id) {
                    events.push(Event::Sighted { contact: id });
                    let name = &def.raids[self.contacts[k].raid].name;
                    self.notice(def.words.reacquired.replacen("%s", name, 1), NoticeKind::Contact, events);
                    continue;
                }
                self.tracked.entry(id).or_insert(0);
                // Alien activity: a sighting the player is alerted to, at the fleet (§14.7).
                self.count_activity(def, pos, 0);
                // `react_on_detect` (the original: 25 + 10 × level %): the contact turns
                // on the base that saw it. A plan's shipment keeps its course.
                let react = def.raids[self.contacts[k].raid].react_on_detect;
                // (One seen by a probe has no base to turn on.)
                let base = seer.filter(|_| react > 0.0 && self.contacts[k].plan.is_none() && self.roll() < react);
                if let Some(seer) = base {
                    let to = self.bases[seer].system;
                    // On a lane map it follows the lanes from where it is.
                    let route = match def.map.travel {
                        Travel::Lanes => self.rival_course(def, pos, self.systems[to].pos),
                        Travel::Free => Vec::new(),
                    };
                    let c = &mut self.contacts[k];
                    (c.target_base, c.dest, c.route) = (Some(seer), self.systems[to].pos, route);
                }
                let raid = &def.raids[self.contacts[k].raid];
                let what = match self.contacts[k].target_base {
                    Some(b) if self.course_known(def, &self.contacts[k]) => {
                        format!(", heading for {}", self.bases[b].name)
                    }
                    Some(_) => ", on a lane we have not charted".into(),
                    None => String::new(),
                };
                events.push(Event::Sighted { contact: self.contacts[k].id });
                self.notice(format!("Contact: {}{what}", raid.name), NoticeKind::Contact, events);
            }
        }
    }

    /// Flies the intercepting craft; reaching a contact that is not already `fought`
    /// off-screen raises a battle.
    fn fly_interceptions(&mut self, def: &StrategyDef, dt: f64, fought: &[u32], events: &mut Vec<Event>) {
        // Interceptions fly to their contacts; meeting one is a battle.
        for k in 0..self.craft.len() {
            let Some((id, mut pos)) = self.craft[k].away else { continue };
            let speed = self.craft_speed(def, k) * self.fuel_factor(def, k) * dt as f32;
            // On a lane map a contact on the lane they are on is met there. Any other is
            // followed along the lanes: from star to star, and never across between them.
            if let (Travel::Lanes, Some(c)) = (def.map.travel, self.contacts.iter().find(|c| c.id == id)) {
                let straight = self.flies_straight(def, &self.squadron(k));
                match self.pursue(def, straight, pos, c) {
                    Pursuit::Straight => self.craft[k].route.clear(),
                    _ if !self.craft[k].route.is_empty() => {}
                    Pursuit::By(way) => self.craft[k].route = way,
                    Pursuit::Wait => continue,
                }
            }
            // Lane stops first (to the contact's system, or home).
            if let Some(next) = self.craft[k].route.first().copied() {
                if travel(&mut pos, next, speed) {
                    self.craft[k].route.remove(0);
                }
                let home = self.base_pos(self.craft[k].base);
                let done = id == u32::MAX && self.craft[k].route.is_empty() && pos == home;
                self.craft[k].away = Some((id, pos));
                if done {
                    self.land(def, k, events);
                }
                continue;
            }
            match self.contacts.iter().find(|c| c.id == id).map(|c| c.pos) {
                Some(at) => {
                    let met = travel(&mut pos, at, speed);
                    self.craft[k].away = Some((id, pos));
                    // A contact already being fought off-screen raises no new interception.
                    if met
                        && !fought.contains(&id)
                        && !events.iter().any(|e| matches!(e, Event::Battle { .. }))
                        && self.engages(def, id, events)
                    {
                        events.push(Event::Battle { contact: id });
                    }
                }
                None if self.craft[k].patrol.is_some_and(|_| id != u32::MAX) => {
                    // On patrol: to its point, and there it stays.
                    let post = self.craft[k].patrol.unwrap_or(pos);
                    travel(&mut pos, post, speed);
                    self.craft[k].away = Some((id, pos));
                }
                None => {
                    // The contact is gone: fly home (along the lanes on a lane map).
                    let home = self.base_pos(self.craft[k].base);
                    if def.map.travel == Travel::Lanes && id != u32::MAX {
                        self.turn(def, k, u32::MAX, home);
                        continue;
                    }
                    // A save from before 0.22.146 may have craft on their way straight home, across
                    // open space. They go on by the lanes; on their last leg there is no star left
                    // to pass, and `way` is empty.
                    let straight = self.flies_straight(def, &[k]) || self.straight_on(def, pos, home);
                    let way = self.way_to_meet(def, straight, pos, home);
                    if !way.is_empty() {
                        self.craft[k].route = way;
                        continue;
                    }
                    let done = travel(&mut pos, home, speed);
                    self.craft[k].away = Some((u32::MAX, pos));
                    if done {
                        self.land(def, k, events);
                    }
                }
            }
        }
    }
}

/// Whether the rival's planner sends the raid `id` itself (`alien_bases:`).
pub(super) fn planned_raid(def: &StrategyDef, id: &str) -> bool {
    def.alien_bases.as_ref().is_some_and(|a| {
        a.base_raids.iter().any(|r| r == id)
            || a.outpost_raid.as_deref() == Some(id)
            || a.opp_raid.as_deref() == Some(id)
            || a.freighter_raid.as_deref() == Some(id)
            || a.assault_base.as_deref() == Some(id)
            || a.assault_outpost.as_deref() == Some(id)
            || a.blockade.as_ref().is_some_and(|b| b.raid == id)
            || a.minor.as_ref().is_some_and(|m| m.raid == id)
            || a.scouts.as_ref().and_then(|s| s.raid.as_deref()) == Some(id)
    })
}
