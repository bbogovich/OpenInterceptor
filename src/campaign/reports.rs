//! # The reports: what the campaign tells the player each week and month
//!
//! The campaign writes a [`Report`] when a week or a month ends, when base modules come on
//! line and when a research topic is finished, and hands it to the screen as
//! [`Event::Report`]. A report is only words: a title and [`Row`]s, one after another. The
//! screen puts them in a box of the skin and scrolls them.
//!
//! What a report says, and in which order, is the pack's (`reports:`,
//! [`ReportsDef`](crate::content::strategy::ReportsDef)). A campaign without it has the plain
//! notices of old.
//!
//! **Choosing advice and news.** The first tip whose conditions hold is given; every
//! `news.every`th weekly report has an article instead, from a story picked at random and told
//! to its end. Their rolls use a generator of their own, seeded from the campaign's: writing a
//! report therefore never changes what happens in the campaign.

use super::*;
use crate::content::strategy::{About, Date, ReportDef, ReportsDef, Section, Show};

/// Hours in a week.
const WEEK: f64 = 168.0;

/// Which report it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    Weekly,
    Monthly,
    /// Base modules that came on line.
    Modules,
    /// A finished research topic.
    Research,
    /// A freighter's load taken in at a base.
    Cargo,
}

/// Something a freighter brought: what, how much, to which base, and the system of the
/// outpost it came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Landed {
    pub base: usize,
    pub from: Option<usize>,
    pub product: Product,
    pub count: u32,
}

impl ReportKind {
    /// The box of the skin it is shown in (`dialog.boxes.<name>`), and the kind of notice it
    /// is to the clock.
    pub fn look(self) -> (&'static str, NoticeKind) {
        match self {
            ReportKind::Weekly => ("weekly", NoticeKind::Report),
            ReportKind::Monthly => ("monthly", NoticeKind::Report),
            ReportKind::Modules => ("module_built", NoticeKind::ModuleBuilt),
            ReportKind::Research => ("research_complete", NoticeKind::ResearchComplete),
            ReportKind::Cargo => ("cargo_delivered", NoticeKind::Delivery),
        }
    }
}

/// One line of a report (a long text takes as many lines as it needs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// Words across the whole width.
    Text(String),
    /// The same as a heading, or a warning.
    Strong(String),
    /// Two columns, `strong` like a heading.
    Pair {
        left: String,
        right: String,
        strong: bool,
    },
    /// A line drawn across.
    Rule,
    Blank,
}

/// A report for the player to read.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub kind: ReportKind,
    pub title: String,
    /// A line under the title (empty: none).
    pub subtitle: String,
    /// A sentence in a pane of its own (empty: none).
    pub text: String,
    pub rows: Vec<Row>,
    /// The research topic it is about.
    pub topic: Option<usize>,
}

/// What the reports remember from one to the next (saved).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReportLog {
    /// Weeks reported on.
    pub week: u32,
    /// Weekly reports since the last with news.
    pub since_news: u32,
    /// How often each tip was given, by id.
    pub told: Vec<(String, u32)>,
    pub last_tip: Option<String>,
    /// The news story being told, and how many articles of each were printed, by id.
    pub story: Option<String>,
    pub printed: Vec<(String, u32)>,
    /// Missions flown, won and lost.
    pub missions: [u32; 3],
    /// What the outposts paid in the last month reported on, and the systems they were in.
    pub paid: Option<f64>,
    pub outposts: Vec<usize>,
}

/// The count of `id` in one of the log's lists.
fn count(list: &[(String, u32)], id: &str) -> u32 {
    list.iter().find(|(x, _)| x == id).map_or(0, |(_, n)| *n)
}

/// Adds one to it.
fn add_one(list: &mut Vec<(String, u32)>, id: &str) {
    match list.iter_mut().find(|(x, _)| x == id) {
        Some((_, n)) => *n += 1,
        None => list.push((id.to_string(), 1)),
    }
}

/// What a month brought, for its report.
pub(super) struct Month {
    pub month_score: f64,
    pub costs: f64,
    /// Each outpost's payment: whose it is, and the money.
    pub payments: Vec<(String, f64)>,
    /// The systems with outposts before the month's end changed them.
    pub before: Vec<usize>,
    /// The rating of the campaign's `evaluations`.
    pub rating: String,
}

/// Puts `values` into `text`, one for each `%s` or `%d` in turn. Values without a place are
/// left out; a place without a value stays empty.
pub fn fill(text: &str, values: &[&str]) -> String {
    let mut out = String::new();
    let mut values = values.iter();
    let mut rest = text;
    while let Some(k) = rest.find('%') {
        out.push_str(&rest[..k]);
        let tail = &rest[k..];
        // (`%` is one byte, so slicing behind it stays on a character's edge.)
        match tail[1..].chars().next() {
            Some('s' | 'd') => {
                out.push_str(values.next().copied().unwrap_or_default());
                rest = &tail[2..];
            }
            _ => {
                out.push('%');
                rest = &tail[1..];
            }
        }
    }
    out + rest
}

/// A whole number with a comma between the thousands.
pub fn grouped(v: f64) -> String {
    let digits = format!("{:.0}", shown(v).abs());
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if shown(v) < 0.0 {
        out.insert(0, '-');
    }
    out
}

/// A line of a pack as a row: a line break in it divides two columns.
fn row(line: &str, strong: bool) -> Row {
    let parts: Vec<&str> = line.split('\n').map(str::trim).filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        [] => Row::Blank,
        [left, right] => Row::Pair { left: left.to_string(), right: right.to_string(), strong },
        _ if strong => Row::Strong(parts.join(" ")),
        _ => Row::Text(parts.join(" ")),
    }
}

/// `date` in the pack's way of writing (`reports.date`).
fn dated(r: &ReportsDef, date: Date) -> String {
    let month = r.months.get(date.month as usize - 1).map_or("", String::as_str);
    r.date
        .replace("{month}", month)
        .replace("{dd}", &format!("{:02}", date.day))
        .replace("{d}", &date.day.to_string())
        .replace("{year}", &date.year.to_string())
}

/// A heading between two lines, if there is one.
fn head(rows: &mut Vec<Row>, heading: &str) {
    if !heading.is_empty() {
        rows.extend([Row::Rule, Row::Strong(heading.to_string()), Row::Rule]);
    }
}

impl Campaign {
    /// How often the weekly report gave tip `id`.
    pub(super) fn told(&self, id: &str) -> u32 {
        count(&self.reports.told, id)
    }

    /// Counts a mission flown and how it ended.
    pub(super) fn count_mission(&mut self, won: bool) {
        self.reports.missions[0] += 1;
        self.reports.missions[if won { 1 } else { 2 }] += 1;
    }

    /// Whose the outpost in `system` is: its owner, else the system's own name.
    pub fn outpost_owner(&self, def: &StrategyDef, system: usize) -> String {
        let owner = def.outposts.as_ref().and_then(|o| o.owner(system));
        owner.unwrap_or(&self.systems[system].name).to_string()
    }

    /// Each owner's payment this month; owners with several outposts have one sum.
    pub(super) fn outpost_payments(&self, def: &StrategyDef) -> Vec<(String, f64)> {
        let Some(rules) = &def.outposts else { return Vec::new() };
        let mut out: Vec<(String, f64)> = Vec::new();
        for o in &self.outposts {
            let paid = o.income(rules, self.hours);
            let owner = self.outpost_owner(def, o.system);
            match out.iter_mut().find(|(x, _)| *x == owner) {
                Some((_, sum)) => *sum += paid,
                None => out.push((owner, paid)),
            }
        }
        out
    }

    /// Whether a condition holds, its rolls taken from `rng`.
    fn asked(&self, def: &StrategyDef, when: Option<&Expr>, rng: &mut u64) -> bool {
        let Some(e) = when else { return true };
        let cx = Cx { c: self, def, base: None, system: None, rng: Cell::new(*rng) };
        let holds = match e.eval(&cx) {
            Value::Num(n) => n != 0.0,
            Value::Bool(b) => b,
        };
        *rng = cx.rng.get();
        holds
    }

    /// The end of a week: its report, if the campaign has one.
    pub(super) fn end_week(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        let Some((all, weekly)) = def.reports.as_ref().and_then(|r| Some((r, r.weekly.as_ref()?))) else { return };
        let week = (self.hours / WEEK).floor() as u32;
        if week <= self.reports.week {
            return;
        }
        self.reports.week = week;
        events.push(Event::Report(self.write_report(def, all, weekly, ReportKind::Weekly, None)));
    }

    /// The month's report.
    pub(super) fn month_report(&mut self, def: &StrategyDef, month: &Month) -> Option<Report> {
        let all = def.reports.as_ref()?;
        let report = all.monthly.as_ref()?;
        let r = self.write_report(def, all, report, ReportKind::Monthly, Some(month));
        self.reports.paid = Some(month.payments.iter().map(|(_, v)| v).sum());
        self.reports.outposts = self.outposts.iter().map(|o| o.system).collect();
        Some(r)
    }

    /// The report of modules that came on line: `built` is each base and its modules.
    pub(super) fn modules_report(&self, def: &StrategyDef, built: &[(String, Vec<String>)]) -> Option<Report> {
        let r = def.reports.as_ref()?.modules.as_ref()?;
        let mut rows = Vec::new();
        for (base, modules) in built {
            rows.extend([Row::Rule, Row::Strong(base.clone()), Row::Rule]);
            rows.extend(modules.iter().cloned().map(Row::Text));
            rows.push(Row::Blank);
        }
        Some(Report {
            kind: ReportKind::Modules,
            title: r.title.clone(),
            subtitle: r.subtitle.clone(),
            text: r.text.clone(),
            rows,
            topic: None,
        })
    }

    /// What a product is called: a pilot by name.
    pub(super) fn product_name(&self, def: &StrategyDef, product: Product) -> String {
        match product {
            Product::Item(i) => def.items[i].name.clone(),
            Product::Hull(h) => def.hulls[h].name.clone(),
            Product::Pilot(p) => self.pilots.get(p).map_or_else(String::new, |x| x.name.clone()),
            Product::Craft(k) => self.craft.get(k).map_or_else(String::new, |x| x.name.clone()),
        }
    }

    /// The report of a freighter's `load` (all of it for one base, from one outpost).
    pub(super) fn cargo_report(&self, def: &StrategyDef, load: &[Landed]) -> Option<Report> {
        let r = def.reports.as_ref()?.cargo.as_ref()?;
        let first = load.first()?;
        let base = &self.bases[first.base].name;
        let text = match first.from.and_then(|s| Some((s, self.systems.get(s)?))) {
            Some((s, system)) => {
                let owner = self.outpost_owner(def, s);
                let outpost = match owner.is_empty() || owner == system.name {
                    true => system.name.clone(),
                    false => format!("{owner} ({})", system.name),
                };
                fill(&r.text, &[&outpost, base])
            }
            None => fill(&r.text_direct, &[base]),
        };
        let mut rows = Vec::new();
        for l in load {
            let name = self.product_name(def, l.product);
            let (name, line) = match l.product {
                Product::Item(_) => (name, &r.item),
                Product::Pilot(_) | Product::Craft(_) => (name, &r.pilot),
                Product::Hull(_) if l.count > 1 => (format!("{} x {name}", l.count), &r.ship),
                Product::Hull(_) => (name, &r.ship),
            };
            rows.extend([Row::Strong(name), Row::Text(fill(line, &[&l.count.to_string()]))]);
        }
        Some(Report {
            kind: ReportKind::Cargo,
            title: r.title.clone(),
            subtitle: String::new(),
            text,
            rows,
            topic: None,
        })
    }

    /// The report of a finished research topic.
    pub(super) fn research_report(&self, def: &StrategyDef, topic: usize) -> Option<Report> {
        let r = def.reports.as_ref()?.research.as_ref()?;
        Some(Report {
            kind: ReportKind::Research,
            title: r.title.clone(),
            subtitle: r.subtitle.clone(),
            text: fill(&r.text, &[&def.research[topic].name]),
            rows: Vec::new(),
            topic: Some(topic),
        })
    }

    /// A report as it would be written now, without the campaign remembering it (to try a
    /// pack's words): `weekly`, `news` (a weekly one with an article), `monthly`, `modules`
    /// (every module in place), `research` (the first topic known, else the first) or `cargo`
    /// (an item, a ship and a pilot).
    pub fn sample_report(&self, def: &StrategyDef, name: &str) -> Option<Report> {
        let all = def.reports.as_ref()?;
        let mut c = self.clone();
        match name {
            "weekly" | "news" => {
                c.reports.since_news = if name == "news" { all.news_every } else { 0 };
                Some(c.write_report(def, all, all.weekly.as_ref()?, ReportKind::Weekly, None))
            }
            "monthly" => {
                c.hours += MONTH;
                let month = Month {
                    month_score: c.month_score,
                    costs: c.this_month.maintenance,
                    payments: c.outpost_payments(def),
                    before: c.outposts.iter().map(|o| o.system).collect(),
                    rating: def.evaluations.first().map_or_else(String::new, |e| e.rating.clone()),
                };
                c.month_report(def, &month)
            }
            "modules" => {
                let names = |b: &Base| b.modules.iter().map(|m| def.modules[m.module].name.clone()).collect();
                let built: Vec<(String, Vec<String>)> = c.bases.iter().map(|b| (b.name.clone(), names(b))).collect();
                c.modules_report(def, &built)
            }
            "cargo" => {
                let from = c.outposts.first().map(|o| o.system);
                let some = |n: usize, product: Product| (n > 0).then_some(product);
                let load = [
                    (some(def.items.len(), Product::Item(0)), 5),
                    (some(def.hulls.len(), Product::Hull(0)), 1),
                    (some(c.pilots.len(), Product::Pilot(0)), 1),
                ];
                let load: Vec<Landed> = load
                    .into_iter()
                    .filter_map(|(p, count)| Some(Landed { base: 0, from, product: p?, count }))
                    .collect();
                c.cargo_report(def, &load)
            }
            "research" if !def.research.is_empty() => {
                // One with a page of its own in the databank, when none is known yet.
                let topics = def.story.encyclopaedia.iter().filter_map(|e| e.topic.as_ref());
                let page = topics.filter_map(|t| def.research.iter().position(|r| &r.id == t)).next();
                c.research_report(def, c.known.iter().position(|k| *k).or(page).unwrap_or(0))
            }
            _ => None,
        }
    }

    /// Writes a weekly or monthly report, section by section.
    fn write_report(
        &mut self,
        def: &StrategyDef,
        all: &ReportsDef,
        report: &ReportDef,
        kind: ReportKind,
        month: Option<&Month>,
    ) -> Report {
        // The report's own rolls: from the campaign's state, without moving it on. (An odd
        // multiplier never maps two states to one; `| 1` keeps the generator from 0.)
        let mut rng = (self.rng ^ self.hours.to_bits()).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut rows = Vec::new();
        for s in &report.sections {
            if self.asked(def, s.when.as_ref(), &mut rng) {
                self.write_section(def, all, s, month, &mut rng, &mut rows);
            }
        }
        // The month that has just ended: that of its middle, as this one's first day may be
        // the next month's by the calendar.
        let middle = def.start.date.plus_days(((self.hours - MONTH / 2.0).max(0.0) / 24.0) as u32);
        let name = all.months.get(middle.month as usize - 1).map_or("", String::as_str);
        Report {
            kind,
            title: fill(&report.title, &[&dated(all, self.date(def))]),
            subtitle: fill(&report.subtitle, &[name, &middle.year.to_string()]),
            text: report.text.clone(),
            rows,
            topic: None,
        }
    }

    /// One section's rows.
    fn write_section(
        &mut self,
        def: &StrategyDef,
        all: &ReportsDef,
        s: &Section,
        month: Option<&Month>,
        rng: &mut u64,
        rows: &mut Vec<Row>,
    ) {
        let money = |v: f64| fill(&all.money, &[&grouped(v)]);
        let whole = |v: f64| format!("{:.0}", shown(v));
        if s.show != Show::Bulletin {
            head(rows, &s.heading);
        }
        match s.show {
            Show::Score => {
                rows.push(row(&fill(&s.word("total"), &[&whole(self.score)]), s.strong));
                if !s.word("month").is_empty() {
                    let v = month.map_or(self.month_score, |m| m.month_score);
                    rows.push(row(&fill(&s.word("month"), &[&whole(v)]), s.strong));
                }
            }
            Show::Bulletin => {
                if !self.write_bulletin(def, all, rng, rows) {
                    return;
                }
            }
            Show::Missions => {
                let m = self.reports.missions.map(|v| v.to_string());
                rows.push(row(&fill(&s.word("text"), &[&m[0], &m[1], &m[2]]), s.strong));
            }
            Show::Text => rows.push(row(&s.word("text"), s.strong)),
            Show::Outposts => {
                let payments = month.map_or_else(|| self.outpost_payments(def), |m| m.payments.clone());
                let sum: f64 = payments.iter().map(|(_, v)| v).sum();
                for (owner, v) in payments.iter().filter(|(_, v)| *v != 0.0) {
                    rows.push(Row::Pair { left: owner.clone(), right: money(*v), strong: false });
                }
                if !s.word("dashes").is_empty() {
                    rows.push(Row::Pair { left: String::new(), right: s.word("dashes"), strong: false });
                }
                rows.push(Row::Pair { left: s.word("sum").trim().into(), right: money(sum), strong: true });
                let line = |rows: &mut Vec<Row>| {
                    if !s.word("separator").is_empty() {
                        rows.push(Row::Text(s.word("separator")));
                    }
                };
                line(rows);
                // (The first month has nothing to compare with.)
                if let Some(before) = self.reports.paid {
                    let words = match shown(sum - before) {
                        d if d > 0.0 => s.word("more"),
                        d if d < 0.0 => s.word("less"),
                        _ => s.word("same"),
                    };
                    rows.push(Row::Text(fill(&words, &[&money((sum - before).abs())])));
                    line(rows);
                }
            }
            Show::Costs => {
                let v = month.map_or(self.this_month.maintenance, |m| m.costs);
                rows.push(row(&fill(&s.word("total"), &[&money(v)]), s.strong));
            }
            Show::Founded | Show::Withdrawn => {
                let now: Vec<usize> = self.outposts.iter().map(|o| o.system).collect();
                let systems: Vec<usize> = if s.show == Show::Founded {
                    let since = (self.hours - MONTH).max(0.0);
                    self.outposts.iter().filter(|o| o.founded > since).map(|o| o.system).collect()
                } else {
                    // Those of the last report, or (the first time) of before the month's end.
                    let before = match self.reports.paid {
                        Some(_) => &self.reports.outposts,
                        None => month.map_or(&now, |m| &m.before),
                    };
                    before.iter().copied().filter(|x| !now.contains(x)).collect()
                };
                for &x in &systems {
                    let (owner, system) = (self.outpost_owner(def, x), self.systems[x].name.clone());
                    rows.push(row(&fill(&s.word("text"), &[&owner, &system]), s.strong));
                }
                if systems.is_empty() {
                    rows.push(row(&s.word("none"), s.strong));
                }
            }
            Show::Rating => {
                let band = s.bands.iter().find(|(least, _)| self.score >= *least).map(|(_, t)| t.clone());
                let rating = band.or_else(|| month.map(|m| m.rating.clone())).unwrap_or_default();
                rows.push(row(&rating, s.strong));
            }
        }
        rows.extend((0..s.gap).map(|_| Row::Blank));
    }

    /// The advice, or in every `news_every`th report the news. `false`: there is neither.
    fn write_bulletin(&mut self, def: &StrategyDef, all: &ReportsDef, rng: &mut u64, rows: &mut Vec<Row>) -> bool {
        if self.reports.since_news + 1 >= all.news_every {
            if let Some((headline, text)) = self.next_article(def, all, rng) {
                self.reports.since_news = 0;
                head(rows, &all.news_heading);
                rows.extend([Row::Text(headline), Row::Blank, Row::Text(text)]);
                return true;
            }
        }
        self.reports.since_news += 1;
        let Some((id, text)) = self.next_tip(def, all, rng) else { return false };
        add_one(&mut self.reports.told, &id);
        self.reports.last_tip = Some(id);
        head(rows, &all.advice_heading);
        rows.extend([Row::Text(text), Row::Blank]);
        true
    }

    /// The first tip that applies, with its names filled in.
    fn next_tip(&self, def: &StrategyDef, all: &ReportsDef, rng: &mut u64) -> Option<(String, String)> {
        for t in &all.tips {
            let spent = t.times > 0 && self.told(&t.id) >= t.times;
            let again = t.apart && self.reports.last_tip.as_deref() == Some(t.id.as_str());
            if spent || again || !self.asked(def, t.when.as_ref(), rng) {
                continue;
            }
            // (Rolled only for a tip whose turn it is.)
            if t.chance < 1.0 && next_random(rng) >= t.chance {
                continue;
            }
            let names = match t.about {
                None => Vec::new(),
                Some(About::RivalOutpost) => {
                    let unknown = self.aliens.outposts.iter().find(|o| !aliens::known(self, def, o.system));
                    let Some(o) = unknown else { continue };
                    let near = |x: &usize| {
                        *x != o.system
                            && !self.systems[*x].hidden
                            && distance(self.systems[*x].pos, self.systems[o.system].pos) <= t.mislead_within
                    };
                    let other = (next_random(rng) < t.mislead).then(|| (0..self.systems.len()).find(near)).flatten();
                    vec![self.systems[other.unwrap_or(o.system)].name.clone()]
                }
                Some(About::BestOutpost) => {
                    let Some(rules) = &def.outposts else { continue };
                    let pays = |o: &outposts::Outpost| o.income(rules, self.hours);
                    let best = self.outposts.iter().filter(|o| pays(o) > 0.0);
                    let Some(o) = best.max_by(|a, b| pays(a).total_cmp(&pays(b))) else { continue };
                    vec![self.outpost_owner(def, o.system), self.systems[o.system].name.clone()]
                }
            };
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            return Some((t.id.clone(), fill(&t.text, &names)));
        }
        None
    }

    /// The next article of the story being told, or the first of another picked at random.
    fn next_article(&mut self, def: &StrategyDef, all: &ReportsDef, rng: &mut u64) -> Option<(String, String)> {
        let printed = |c: &Campaign, id: &str| count(&c.reports.printed, id) as usize;
        let running = self.reports.story.clone();
        let going_on = all
            .stories
            .iter()
            .find(|s| running.as_deref() == Some(s.id.as_str()) && printed(self, &s.id) < s.articles.len());
        let story = match going_on {
            Some(s) => s,
            None => {
                let mut open = Vec::new();
                for s in &all.stories {
                    let ready = s.after.as_ref().is_none_or(|a| printed(self, a) > 0);
                    if ready && printed(self, &s.id) < s.articles.len() && self.asked(def, s.when.as_ref(), rng) {
                        open.push(s);
                    }
                }
                if open.is_empty() {
                    return None;
                }
                // (`next_random` is below 1, so the index is below the length; `min` in case
                // of rounding.)
                open[((next_random(rng) * open.len() as f32) as usize).min(open.len() - 1)]
            }
        };
        let article = story.articles.get(printed(self, &story.id)).cloned();
        self.reports.story = Some(story.id.clone());
        add_one(&mut self.reports.printed, &story.id);
        article
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    const REPORTS: &str =
        "outposts: {exchange_rate: 100, yield_table: [[100], [100], [100]], owners: [Acme, Bolt], min_age: 1d}
reports:
  date: \"{dd} {month} {year}\"
  cargo: {text: \"From %s to %s\", text_direct: Arrived at %s, item: \"%d stored\", ship: In its bay}
  money: \"$%s\"
  weekly:
    title: Week to %s
    sections:
      - {show: score, heading: Score, total: \"%d points\"}
      - {show: bulletin}
      - {show: missions, heading: Missions, text: \"%d/%d/%d\"}
      - {show: text, when: bases_researching == 0, strong: yes, text: Idle}
  monthly:
    title: Month
    subtitle: \"%s, %d\"
    sections:
      - {show: score, total: \"Total\\n%d\", month: \"Month\\n%d\"}
      - {show: outposts, sum: Sum, more: \"up %s\", less: \"down %s\", same: same, dashes: \"--\"}
      - {show: costs, total: \"%s\"}
      - {show: founded, text: \"%s at %s\", none: nobody came}
      - {show: withdrawn, text: \"%s at %s\", none: nobody left}
      - {show: rating, bands: [[1000, Fine], [Dire]]}
  modules: {title: On line, text: Built}
  research: {title: Done, text: \"About %s.\"}
  advice:
    heading: Advice
    tips:
      first: {text: One, when: day < 10}
      second: {text: Two, times: 0, apart: yes}
      third: {text: Three, times: 0, when: told(second) > 0}
  news:
    heading: News
    every: 3
    stories:
      a: {articles: [{headline: A1, text: a1}, {headline: A2, text: a2}]}
      b: {after: a, articles: [{headline: B1, text: b1}]}
";

    fn sample() -> (StrategyDef, Campaign) {
        let (d, errors) = build(&format!("{SAMPLE}{REPORTS}"));
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        c.raid_wins.clear();
        (d, c)
    }

    fn weekly(c: &mut Campaign, d: &StrategyDef, week: u32) -> Report {
        c.hours = week as f64 * WEEK;
        let mut events = Vec::new();
        c.end_week(d, &mut events);
        match events.pop() {
            Some(Event::Report(r)) => r,
            e => panic!("no report in week {week}: {e:?}"),
        }
    }

    fn says(r: &Report, t: &str) -> bool {
        r.rows.iter().any(|x| matches!(x, Row::Text(s) | Row::Strong(s) if s == t))
    }

    #[test]
    fn values_fill_a_text_in_turn() {
        assert_eq!(fill("%s of %d, 5 % off", &["a", "2", "x"]), "a of 2, 5 % off");
        assert_eq!(fill("%s and %s", &["a"]), "a and ");
        assert_eq!(fill("ends in %", &[]), "ends in %");
        assert_eq!(
            (grouped(1234567.0), grouped(-999.6), grouped(-0.2)),
            ("1,234,567".into(), "-1,000".into(), "0".into())
        );
        assert_eq!(row("\nLeft: \n12", true), Row::Pair { left: "Left:".into(), right: "12".into(), strong: true });
    }

    #[test]
    fn every_third_week_has_news_and_a_story_is_told_to_its_end() {
        let (d, mut c) = sample();
        c.score = 777.0;
        let r = weekly(&mut c, &d, 1);
        assert!(r.title.starts_with("Week to 0") && says(&r, "777 points") && says(&r, "One") && says(&r, "Advice"));
        assert!(says(&r, "Idle") || c.bases.iter().any(|b| !b.studies.is_empty()));
        assert!(says(&weekly(&mut c, &d, 2), "Two"), "the first tip is spent");
        let news = weekly(&mut c, &d, 3);
        assert!(says(&news, "News") && says(&news, "A1") && !says(&news, "Advice"), "{news:?}");
        assert!(says(&weekly(&mut c, &d, 4), "Three"), "the second tip never comes twice running");
        assert!(says(&weekly(&mut c, &d, 5), "Two"));
        assert!(says(&weekly(&mut c, &d, 6), "A2"), "the story goes on");
        weekly(&mut c, &d, 7);
        weekly(&mut c, &d, 8);
        assert!(says(&weekly(&mut c, &d, 9), "B1"), "then the one that waited for it");
        weekly(&mut c, &d, 10);
        weekly(&mut c, &d, 11);
        assert!(says(&weekly(&mut c, &d, 12), "Advice"), "no news left: advice");
    }

    #[test]
    fn reports_never_change_the_campaign_s_rolls() {
        let (d, mut c) = sample();
        let before = c.rng;
        for w in 1..8 {
            weekly(&mut c, &d, w);
        }
        assert_eq!(c.rng, before);
    }

    #[test]
    fn the_month_compares_payments_and_names_who_came_and_left() {
        let (d, mut c) = sample();
        let outpost = |system, founded| outposts::Outpost {
            system,
            funding: 0.75,
            founded,
            opps: vec![(1, 0)],
            freighter_free: 0.0,
            ..Default::default()
        };
        c.outposts = vec![outpost(0, 0.0), outpost(1, 0.0)];
        c.hours = MONTH;
        let month = |c: &Campaign, before: Vec<usize>| Month {
            month_score: 40.0,
            costs: 1500.0,
            payments: c.outpost_payments(&d),
            before,
            rating: "x".into(),
        };
        let m = month(&c, vec![0, 1]);
        let r = c.month_report(&d, &m).unwrap();
        assert!(!says(&r, "same") && says(&r, "nobody came") && says(&r, "nobody left") && says(&r, "Dire"));
        assert!(r.rows.contains(&Row::Pair { left: "Month".into(), right: "40".into(), strong: false }));
        assert!(r.rows.contains(&Row::Pair { left: "Sum".into(), right: "$15,000".into(), strong: true }));
        assert!(says(&r, "$1,500"));
        // Next month one outpost has gone and another come (too young to pay).
        c.hours = 2.0 * MONTH;
        c.outposts = vec![outpost(0, 0.0), outpost(2, c.hours)];
        c.score = 5000.0;
        let m = month(&c, vec![0, 1]);
        let r = c.month_report(&d, &m).unwrap();
        let name = |s: usize| c.systems[s].name.clone();
        assert!(says(&r, "down $7,500") && says(&r, "Fine"), "{:?}", r.rows);
        assert!(says(&r, &format!("Acme at {}", name(2))) && says(&r, &format!("Bolt at {}", name(1))));
    }

    #[test]
    fn modules_and_topics_have_their_reports() {
        let (d, c) = sample();
        let r = c.modules_report(&d, &[("Home".into(), vec!["Lab".into()])]).unwrap();
        assert_eq!(r.text, "Built");
        assert!(says(&r, "Home") && says(&r, "Lab"));
        let r = c.research_report(&d, 0).unwrap();
        assert_eq!((r.text, r.topic), (format!("About {}.", d.research[0].name), Some(0)));
    }

    #[test]
    fn a_save_keeps_what_was_told() {
        let (d, mut c) = sample();
        for w in 1..5 {
            weekly(&mut c, &d, w);
        }
        c.count_mission(true);
        c.count_mission(false);
        c.reports.paid = Some(12.5);
        c.reports.outposts = vec![1];
        let text = save::write(&c, &d, "test", &[]);
        let back = save::read(&text, &d, &[]).unwrap();
        assert_eq!(back.reports, c.reports);
        assert_eq!(back.reports.missions, [2, 1, 1]);
    }

    #[test]
    fn a_sample_leaves_the_campaign_as_it_is() {
        let (d, c) = sample();
        let before = c.clone();
        for name in ["weekly", "news", "monthly", "modules", "research", "cargo"] {
            assert!(c.sample_report(&d, name).is_some(), "{name}");
        }
        assert!(says(&c.sample_report(&d, "news").unwrap(), "News"));
        assert!(c.sample_report(&d, "gossip").is_none());
        assert_eq!(c, before);
    }

    #[test]
    fn a_delivery_is_announced_load_by_load() {
        let (d, mut c) = sample();
        let laser = Product::Item(d.item("laser").unwrap());
        let rocket = Product::Hull(d.hull("rocket").unwrap());
        c.hours = 10.0;
        let load = |product, count, from| Delivery {
            product,
            base: 0,
            count,
            arrive_at: 10.0,
            held: false,
            from_parts: false,
            from,
        };
        // One freighter with two lots of the same thing and a ship, and goods without one.
        c.deliveries = vec![
            load(laser, 2, Some(1)),
            load(laser, 1, Some(1)),
            load(rocket, 1, Some(1)),
            load(laser, 4, None),
            Delivery { held: true, ..load(laser, 1, Some(1)) },
        ];
        let told = |c: &mut Campaign, d: &StrategyDef| {
            let mut events = Vec::new();
            c.receive_deliveries(d, 10.0, &mut events);
            events
        };
        let mut plain = c.clone();
        let events = told(&mut c, &d);
        let reports: Vec<&Report> =
            events.iter().filter_map(|e| if let Event::Report(r) = e { Some(r) } else { None }).collect();
        assert_eq!(reports.len(), 2, "{events:?}");
        let (system, base) = (&c.systems[1].name, &c.bases[0].name);
        assert!(reports[0].text.contains(system) && reports[0].text.ends_with(&format!("to {base}")));
        assert!(says(reports[0], "3 stored") && says(reports[0], "In its bay"), "{:?}", reports[0].rows);
        assert_eq!(reports[0].rows.len(), 4, "the held one was announced before");
        assert_eq!(reports[1].text, format!("Arrived at {base}"));
        assert!(says(reports[1], "4 stored"));
        // Without the report in the pack, a plain notice tells it.
        let mut d = d;
        d.reports.as_mut().unwrap().cargo = None;
        let events = told(&mut plain, &d);
        assert!(events.iter().all(|e| matches!(e, Event::Notice(t, NoticeKind::Delivery) if t.ends_with("arrived"))));
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn the_clock_brings_them() {
        let (d, mut c) = sample();
        let mut kinds: Vec<ReportKind> = Vec::new();
        // (The clock stops at each event.)
        while c.hours < 800.0 {
            let left = 800.0 - c.hours;
            for e in c.advance(&d, left) {
                if let Event::Report(r) = e {
                    kinds.push(r.kind);
                }
            }
        }
        assert_eq!(kinds.iter().filter(|k| **k == ReportKind::Weekly).count(), 4);
        assert_eq!(kinds.iter().filter(|k| **k == ReportKind::Monthly).count(), 1);
        assert!(c.messages.iter().any(|m| m.text.starts_with("Monthly report")), "still in the log");
    }
}
