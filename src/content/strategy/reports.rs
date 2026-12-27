//! `reports:` — the reports the campaign puts before the player: a weekly one with advice
//! or a piece of news, a monthly one with the money, the modules that came on line, and a
//! finished research topic.
//!
//! A report is a **title** and a list of **sections**; a section names what it shows
//! (`show: score`) and brings its own words, so a campaign chooses the order, leaves
//! sections out and writes them in its own voice. The advice and the news are lists with
//! conditions, the same condition language as everywhere else in the campaign.
//!
//! ```yaml
//! reports:
//!   weekly:
//!     title: "Dispatch of %s"
//!     sections:
//!       - {show: score, heading: Standing, total: "%d points"}
//!       - {show: bulletin}                 # the advice, or every third week the news
//!   advice:
//!     heading: The Admiral advises
//!     tips:
//!       probes: {when: day < 28, text: Send a probe ahead of your patrols.}
//! ```
//!
//! This module only reads the rules; `campaign::reports` writes the reports and the app
//! shows them in the skin's `dialog.boxes`.

use super::source::Source;
use crate::content::schema::{f, Get, Ty};
use crate::formats::yaml::Node;
use crate::script::Expr;

/// What one section shows (`sections[].show`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    /// The score in all (`total`) and this month's (`month`).
    Score,
    /// The advisor's tip, or a news article in every `news.every`th report.
    Bulletin,
    /// Missions flown, won and lost since the campaign began (`text`).
    Missions,
    /// Plain words (`text`), usually with a `when:`.
    Text,
    /// What each outpost's owner paid this month, with the sum and the change.
    Outposts,
    /// What the month cost (`total`).
    Costs,
    /// The outposts founded this month (`text`, or `none`).
    Founded,
    /// The outposts that left this month (`text`, or `none`).
    Withdrawn,
    /// The overall rating: from `bands`, else the campaign's `evaluations`.
    Rating,
}

impl Show {
    /// Every kind by its name in a pack.
    pub const NAMES: [(&'static str, Show); 9] = [
        ("score", Show::Score),
        ("bulletin", Show::Bulletin),
        ("missions", Show::Missions),
        ("text", Show::Text),
        ("outposts", Show::Outposts),
        ("costs", Show::Costs),
        ("founded", Show::Founded),
        ("withdrawn", Show::Withdrawn),
        ("rating", Show::Rating),
    ];
}

/// The names of a section's own words, with what stands there when a pack leaves one out.
const WORDS: [(&str, &str); 10] = [
    ("text", ""),
    ("total", "%d"),
    ("month", ""),
    ("sum", "Total"),
    ("more", "%s more than last month"),
    ("less", "%s less than last month"),
    ("same", "The same as last month"),
    ("none", "None"),
    ("dashes", ""),
    ("separator", ""),
];

/// One section of a report.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub show: Show,
    /// The heading between two lines (empty: no heading).
    pub heading: String,
    /// Shown only while this holds.
    pub when: Option<Expr>,
    /// Drawn as a warning, in the heading's colour (`strong`).
    pub strong: bool,
    /// Empty rows after it.
    pub gap: u32,
    /// The section's words, by name, each in the parts it was written in (see
    /// [`Section::word`]).
    words: Vec<(&'static str, Vec<String>)>,
    /// `bands`: the rating for a score of at least this much, best first.
    pub bands: Vec<(f64, String)>,
}

impl Section {
    /// One of the section's words: the pack's, else the engine's plain English.
    pub fn word(&self, name: &str) -> String {
        let own = self.words.iter().find(|(k, _)| *k == name).map(|(_, v)| v.concat());
        let plain = || WORDS.iter().find(|(k, _)| *k == name).map(|(_, d)| d.to_string());
        own.or_else(plain).unwrap_or_default()
    }
}

/// One report: `weekly`, `monthly`, `modules` or `research`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReportDef {
    /// The title; `%s` is the date.
    pub title: String,
    /// A line under the title; `%s` the month's name and `%d` its year.
    pub subtitle: String,
    /// A sentence in a pane of its own; `%s` is what it is about (the research topic).
    pub text: String,
    pub sections: Vec<Section>,
}

/// `cargo`: what a freighter brought to a base.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CargoDef {
    pub title: String,
    /// A sentence in a pane of its own; `%s` the outpost, `%s` the base.
    pub text: String,
    /// The same for goods no outpost's freighter brought; `%s` the base.
    pub text_direct: String,
    /// The line under an item's name (`%d` how many), a pilot's and a ship's.
    pub item: String,
    pub pilot: String,
    pub ship: String,
}

/// What a tip's `%s` stand for (`about`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    /// The first of the rival's outposts the player does not know of: its system. Mostly
    /// (`mislead`) the tip names another star near it instead.
    RivalOutpost,
    /// The outpost that pays best: its owner and its system.
    BestOutpost,
}

/// One piece of advice.
#[derive(Debug, Clone, PartialEq)]
pub struct Tip {
    pub id: String,
    pub text: String,
    pub when: Option<Expr>,
    /// How often it may be given in all (0: any number of times).
    pub times: u32,
    /// Given with this probability when its turn comes.
    pub chance: f32,
    /// Never twice running.
    pub apart: bool,
    pub about: Option<About>,
    /// With `about: rival_outpost`: how often another star is named, and how far from the
    /// outpost it may lie (map units).
    pub mislead: f32,
    pub mislead_within: f32,
}

/// One news story: articles printed in order, one at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct Story {
    pub id: String,
    pub when: Option<Expr>,
    /// Only after this story's first article has been printed.
    pub after: Option<String>,
    /// Headline and article.
    pub articles: Vec<(String, String)>,
}

/// `reports:`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReportsDef {
    /// How a date is written: `{month}`, `{d}`, `{dd}` and `{year}`.
    pub date: String,
    /// The months' names, January first.
    pub months: Vec<String>,
    /// How an amount of money is written (`%s`: the digits).
    pub money: String,
    pub weekly: Option<ReportDef>,
    pub monthly: Option<ReportDef>,
    pub modules: Option<ReportDef>,
    pub research: Option<ReportDef>,
    pub cargo: Option<CargoDef>,
    /// The heading over the advice, and the advice: the first tip that applies is given.
    pub advice_heading: String,
    pub tips: Vec<Tip>,
    /// The heading over the news; every `news_every`th weekly report has news instead of
    /// advice.
    pub news_heading: String,
    pub news_every: u32,
    pub stories: Vec<Story>,
    /// The lines of the report about the player; empty: the engine's own.
    pub player: Vec<PlayerLine>,
}

/// One line of `reports.player`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerLine {
    /// Its words, columns split at `~`; the first `%d` is the figure.
    pub text: String,
    pub figure: Figure,
}

/// What a line of `reports.player` counts.
#[derive(Debug, Clone, PartialEq)]
pub enum Figure {
    /// Nothing: a heading.
    None,
    /// The sum of these counters (`Campaign::figure`).
    Count(Vec<String>),
    /// The first as a percentage of the second.
    Ratio(String, String),
    /// Not a line but one for each pilot, with their rank.
    Pilots,
}

/// The ids of the tips, for the name table: `told(<tip>)` asks how often one was given.
pub(super) fn tip_ids(node: Option<Node>) -> Vec<String> {
    let Some(n) = node else { return Vec::new() };
    let advice = Get(&n).node("advice").map(Get);
    advice.map_or_else(Vec::new, |a| a.map("tips").iter().map(|(id, _)| id.clone()).collect())
}

/// Reads `reports:`; `None` when the campaign has none.
pub(super) fn parse(src: &Source, errors: &mut Vec<String>) -> Option<ReportsDef> {
    let node = src.global("reports")?;
    let g = Get(&node);
    let text = |g: Get, k: &str, d: &str| g.str(k).unwrap_or(d).to_string();
    let mut report = |key: &str| {
        let r = Get(g.node(key)?);
        let mut sections = Vec::new();
        for (k, s) in r.node("sections").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().map(Get).enumerate() {
            let at = format!("reports.{key}.sections[{k}]");
            match section(src, s, &at, errors) {
                Some(s) => sections.push(s),
                None => errors.push(format!(
                    "{at}.show: '{}' is not one of {}",
                    s.str("show").unwrap_or(""),
                    Show::NAMES.map(|(n, _)| n).join(", ")
                )),
            }
        }
        Some(ReportDef {
            title: text(r, "title", ""),
            subtitle: text(r, "subtitle", ""),
            text: text(r, "text", ""),
            sections,
        })
    };
    let (weekly, monthly, modules, research) =
        (report("weekly"), report("monthly"), report("modules"), report("research"));
    let cargo = g.node("cargo").map(Get).map(|c| CargoDef {
        title: text(c, "title", "Cargo delivered"),
        text: text(c, "text", "A freighter from %s has arrived at %s"),
        text_direct: text(c, "text_direct", "Cargo has arrived at %s"),
        item: text(c, "item", "%d delivered"),
        pilot: text(c, "pilot", "Arrived safely"),
        ship: text(c, "ship", "Arrived safely"),
    });
    let advice = g.node("advice").map(Get);
    let news = g.node("news").map(Get);
    let mut tips = Vec::new();
    for (id, n) in advice.iter().flat_map(|a| a.map("tips")) {
        let t = Get(n);
        let at = format!("reports.advice.tips.{id}");
        let about = match t.str("about") {
            None => None,
            Some("rival_outpost") => Some(About::RivalOutpost),
            Some("best_outpost") => Some(About::BestOutpost),
            Some(o) => {
                errors.push(format!("{at}.about: '{o}' is not rival_outpost or best_outpost"));
                None
            }
        };
        tips.push(Tip {
            id: id.clone(),
            text: text(t, "text", ""),
            when: src.cond(t.str("when"), &format!("{at}.when"), errors),
            times: t.num("times").map_or(1, |v| v.max(0.0) as u32),
            chance: share(t, "chance", 1.0),
            apart: t.bool("apart").unwrap_or(false),
            about,
            mislead: share(t, "mislead", 0.0),
            mislead_within: t.num("mislead_within").unwrap_or(5000.0),
        });
    }
    let mut stories = Vec::new();
    for (id, n) in news.iter().flat_map(|a| a.map("stories")) {
        let s = Get(n);
        let at = format!("reports.news.stories.{id}");
        let articles: Vec<(String, String)> =
            s.node("articles").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().filter_map(article).collect();
        if articles.is_empty() {
            errors.push(format!("{at}.articles: a story needs at least one article"));
        }
        let after = s.str("after").map(str::to_string);
        stories.push(Story {
            id: id.clone(),
            when: src.cond(s.str("when"), &format!("{at}.when"), errors),
            after,
            articles,
        });
    }
    for s in &stories {
        if let Some(a) = s.after.as_ref().filter(|a| !stories.iter().any(|x| x.id == **a)) {
            errors.push(format!("reports.news.stories.{}.after: no story '{a}'", s.id));
        }
    }
    let mut months = g.list("months");
    if months.len() != 12 {
        if !months.is_empty() {
            errors.push(format!("reports.months: expected 12 names, found {}", months.len()));
        }
        months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
            .map(str::to_string)
            .to_vec();
    }
    Some(ReportsDef {
        date: text(g, "date", "{month} {d}, {year}"),
        months,
        money: text(g, "money", "%s"),
        weekly,
        monthly,
        modules,
        research,
        cargo,
        advice_heading: advice.map_or_else(String::new, |a| text(a, "heading", "")),
        tips,
        news_heading: news.map_or_else(String::new, |n| text(n, "heading", "")),
        news_every: news.and_then(|n| n.num("every")).map_or(3, |v| v.max(1.0) as u32),
        stories,
        player: player_lines(g, errors),
    })
}

/// Reads `reports.player`.
fn player_lines(g: Get, errors: &mut Vec<String>) -> Vec<PlayerLine> {
    let mut out = Vec::new();
    for (k, l) in g.node("player").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().map(Get).enumerate() {
        let (count, ratio) = (l.list("count"), l.list("ratio"));
        let figure = match (count.is_empty(), ratio.as_slice()) {
            _ if l.bool("pilots") == Some(true) => Figure::Pilots,
            (false, []) => Figure::Count(count),
            (true, []) => Figure::None,
            (true, [part, whole]) => Figure::Ratio(part.clone(), whole.clone()),
            _ => {
                errors.push(format!("reports.player[{k}]: expected count: [...] or ratio: [part, whole]"));
                continue;
            }
        };
        out.push(PlayerLine { text: l.str("text").unwrap_or_default().to_string(), figure });
    }
    out
}

/// One entry of `sections:`; `None` when its `show` is not known.
fn section(src: &Source, s: Get, at: &str, errors: &mut Vec<String>) -> Option<Section> {
    let show = Show::NAMES.iter().find(|(n, _)| Some(*n) == s.str("show")).map(|(_, k)| *k)?;
    let mut bands = Vec::new();
    for b in s.node("bands").and_then(|n| n.as_seq()).unwrap_or(&[]) {
        match b.as_seq().map(|v| v.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>()).as_deref() {
            // `[text]` alone is the last band: every score below the others.
            Some([t]) => bands.push((f64::NEG_INFINITY, t.to_string())),
            Some([v, t]) if v.trim().parse::<f64>().is_ok() => {
                bands.push((v.trim().parse().unwrap_or_default(), t.to_string()))
            }
            _ => errors.push(format!("{at}.bands: expected [least score, text] rows")),
        }
    }
    Some(Section {
        show,
        heading: s.str("heading").unwrap_or_default().to_string(),
        when: src.cond(s.str("when"), &format!("{at}.when"), errors),
        strong: s.bool("strong").unwrap_or(false),
        gap: s.num("gap").map_or(1, |v| v.max(0.0) as u32),
        // (A text, or a list of texts put together: a key's words around a value.)
        words: WORDS
            .iter()
            .filter_map(|(k, _)| match s.str(k) {
                Some(t) => Some((*k, vec![t.to_string()])),
                None => Some((*k, s.list(k))).filter(|(_, parts)| !parts.is_empty()),
            })
            .collect(),
        bands,
    })
}

/// An article: `{headline, text}`, or a text key `"@key"` for `@key.headline` and `@key.text`
/// (how an imported news file names them, see `formats::newsfile`).
fn article(n: &Node) -> Option<(String, String)> {
    if let Some(key) = n.as_str() {
        return key.starts_with('@').then(|| (format!("{key}.headline"), format!("{key}.text")));
    }
    let g = Get(n);
    Some((g.str("headline").unwrap_or_default().to_string(), g.str("text")?.to_string()))
}

/// A probability, 0 to 1.
fn share(g: Get, key: &str, default: f32) -> f32 {
    g.qty(key, crate::content::schema::Unit::Fraction).unwrap_or(default).clamp(0.0, 1.0)
}

impl ReportsDef {
    /// Every text a player reads, with where it stands, for the text table.
    pub fn texts_mut(&mut self) -> Vec<(String, &mut String)> {
        let mut out: Vec<(String, &mut String)> = vec![
            ("date".into(), &mut self.date),
            ("money".into(), &mut self.money),
            ("advice.heading".into(), &mut self.advice_heading),
            ("news.heading".into(), &mut self.news_heading),
        ];
        out.extend(self.months.iter_mut().map(|m| ("months".into(), m)));
        let reports = [
            ("weekly", &mut self.weekly),
            ("monthly", &mut self.monthly),
            ("modules", &mut self.modules),
            ("research", &mut self.research),
        ];
        if let Some(c) = &mut self.cargo {
            out.extend([
                ("cargo.title".into(), &mut c.title),
                ("cargo.text".into(), &mut c.text),
                ("cargo.text_direct".into(), &mut c.text_direct),
                ("cargo.item".into(), &mut c.item),
                ("cargo.pilot".into(), &mut c.pilot),
                ("cargo.ship".into(), &mut c.ship),
            ]);
        }
        out.extend(self.player.iter_mut().map(|l| ("player.text".into(), &mut l.text)));
        for (key, r) in reports {
            let Some(r) = r else { continue };
            for (k, t) in [("title", &mut r.title), ("subtitle", &mut r.subtitle), ("text", &mut r.text)] {
                out.push((format!("{key}.{k}"), t));
            }
            for (i, s) in r.sections.iter_mut().enumerate() {
                out.push((format!("{key}.sections[{i}].heading"), &mut s.heading));
                for (k, parts) in &mut s.words {
                    out.extend(parts.iter_mut().map(|t| (format!("{key}.sections[{i}].{k}"), t)));
                }
                out.extend(s.bands.iter_mut().map(|(_, t)| (format!("{key}.sections[{i}].bands"), t)));
            }
        }
        out.extend(self.tips.iter_mut().map(|t| (format!("advice.tips.{}", t.id), &mut t.text)));
        for s in &mut self.stories {
            for (h, t) in &mut s.articles {
                out.push((format!("news.stories.{}", s.id), h));
                out.push((format!("news.stories.{}", s.id), t));
            }
        }
        out
    }

    /// Its keys.
    pub(super) fn schema() -> Ty {
        let dict = |t: Ty| Ty::Dict(Box::new(t));
        let list = |t: Ty| Ty::List(Box::new(t));
        // Written whole, or as parts put together.
        let words = || Ty::Either(Box::new(Ty::Text), Box::new(Ty::List(Box::new(Ty::Text))));
        let section = Ty::Struct(vec![
            f(
                "show",
                Ty::Enum(&[
                    "score",
                    "bulletin",
                    "missions",
                    "text",
                    "outposts",
                    "costs",
                    "founded",
                    "withdrawn",
                    "rating",
                ]),
                "what it shows (bulletin: the advice, or the news)",
            ),
            f("heading", Ty::Text, "its heading, between two lines"),
            f("when", Ty::Text, "a condition: shown only while it holds"),
            f("gap", Ty::Num, "empty rows after it (1)"),
            f("strong", Ty::Bool, "its words in the heading's colour (no)"),
            f("text", words(), "text, missions (%d flown, won, lost), founded and withdrawn (%s owner, system)"),
            f("total", words(), "score, costs: the line of the total (%d or %s); a line break starts a column"),
            f("month", words(), "score: the line of this month's score (%d)"),
            f("sum", words(), "outposts: the caption of the sum"),
            f("more", words(), "outposts: a rise since last month (%s the amount)"),
            f("less", words(), "outposts: a fall since last month (%s the amount)"),
            f("same", words(), "outposts: no change since last month"),
            f("none", words(), "founded, withdrawn: there were none"),
            f("dashes", words(), "outposts: drawn under the amounts, before the sum"),
            f("separator", words(), "outposts: drawn above and below the change"),
            f("bands", list(list(Ty::Text)), "rating: [least score, text] rows, best first; [text] is the rest"),
        ]);
        let report = |doc| {
            Ty::Struct(vec![
                f("title", Ty::Text, doc),
                f("subtitle", Ty::Text, "a line under the title (%s the month, %d its year)"),
                f("text", Ty::Text, "a sentence in its own pane (research: %s the topic)"),
                f("sections", list(section.clone()), "what it says, in order"),
            ])
        };
        Ty::Struct(vec![
            f("date", Ty::Text, "how a date is written: {month}, {d}, {dd}, {year} (\"{month} {d}, {year}\")"),
            f("months", list(Ty::Text), "the twelve months' names (Jan ... Dec)"),
            f("money", Ty::Text, "how an amount of money is written, %s its digits (%s)"),
            f(
                "player",
                list(Ty::Struct(vec![
                    f("text", Ty::Text, "the line, columns split at ~; %d is its figure (%% a percent sign)"),
                    f(
                        "count",
                        list(Ty::Text),
                        "the counters to add up: score, month_score, pilots_killed, missions, missions_won, missions_lost, beams_fired, beam_hits, missiles_fired, missile_hits, destroyed(<class>), lost(<class>), bases_lost, modules_lost, outposts_lost, platforms_lost, rival_bases_destroyed, rival_outposts_destroyed, rival_platforms_destroyed",
                    ),
                    f("ratio", list(Ty::Text), "[part, whole]: two counters, shown as a percentage"),
                    f("pilots", Ty::Bool, "instead of a line: one for each pilot, with their rank (no)"),
                ])),
                "the lines of the report about the player (report_player); without them the engine's own",
            ),
            f("weekly", report("the title (%s the date)"), "the report at the end of each week"),
            f("monthly", report("the title (%s the date)"), "the report at the end of each month"),
            f("modules", report("the title"), "base modules that came on line (its rows are the bases and modules)"),
            f("research", report("the title"), "a research topic is finished"),
            f(
                "cargo",
                Ty::Struct(vec![
                    f("title", Ty::Text, "the title"),
                    f("text", Ty::Text, "a sentence in its own pane (%s the outpost, %s the base)"),
                    f("text_direct", Ty::Text, "the same for goods no outpost's freighter brought (%s the base)"),
                    f("item", Ty::Text, "the line under an item's name (%d how many)"),
                    f("pilot", Ty::Text, "the line under a pilot's name"),
                    f("ship", Ty::Text, "the line under a ship's name"),
                ]),
                "a freighter's load has reached a base (without it: a plain notice)",
            ),
            f(
                "advice",
                Ty::Struct(vec![
                    f("heading", Ty::Text, "the heading over a tip"),
                    f(
                        "tips",
                        dict(Ty::Struct(vec![
                            f("text", Ty::Text, "the advice (with about: %s are names)"),
                            f("when", Ty::Text, "a condition; told(<tip>) is how often a tip was given"),
                            f("times", Ty::Num, "how often it may be given in all (1; 0: always)"),
                            f("chance", Ty::Qty(crate::content::schema::Unit::Fraction), "its probability (100 %)"),
                            f("apart", Ty::Bool, "never twice running (no)"),
                            f(
                                "about",
                                Ty::Enum(&["rival_outpost", "best_outpost"]),
                                "what its %s name: the system of an unknown rival outpost, or the owner and system of the outpost that pays best (the tip waits until there is one)",
                            ),
                            f(
                                "mislead",
                                Ty::Qty(crate::content::schema::Unit::Fraction),
                                "rival_outpost: how often a star near the true one is named (0)",
                            ),
                            f("mislead_within", Ty::Num, "rival_outpost: how near, map units (5000)"),
                        ])),
                        "the tips in order: the first that applies is given",
                    ),
                ]),
                "the advisor of the weekly report",
            ),
            f(
                "news",
                Ty::Struct(vec![
                    f("heading", Ty::Text, "the heading over an article"),
                    f("every", Ty::Num, "every how many weekly reports news replaces the advice (3)"),
                    f(
                        "stories",
                        dict(Ty::Struct(vec![
                            f("when", Ty::Text, "a condition for the story to begin"),
                            f("after", Ty::Name, "only once this story has begun"),
                            f(
                                "articles",
                                list(Ty::Either(
                                    Box::new(Ty::Struct(vec![
                                        f("headline", Ty::Text, "its headline"),
                                        f("text", Ty::Text, "the article"),
                                    ])),
                                    Box::new(Ty::Text),
                                )),
                                "its articles in order: {headline, text}, or \"@key\" of an imported news file",
                            ),
                        ])),
                        "news stories: one is picked at random and told to its end",
                    ),
                ]),
                "the news of the weekly report",
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    fn reports(yaml: &str) -> (Option<ReportsDef>, Vec<String>) {
        let (d, errors) = build(&format!("{SAMPLE}reports:\n{yaml}"));
        (d.and_then(|d| d.reports), errors)
    }

    #[test]
    fn a_report_is_read_with_its_sections_and_plain_words() {
        let (r, errors) = reports(
            "  weekly:\n    title: Week of %s\n    sections:\n      - {show: score, heading: Score}\n      \
             - {show: rating, bands: [[100, Good], [Bad]]}\n  \
             advice: {tips: {t1: {text: Look, when: told(t1) == 0, chance: 25%}}}\n  \
             news: {stories: {a: {articles: [\"@n.A_1\", {headline: H, text: T}]}, b: {after: a, articles: [{text: T}]}}}\n",
        );
        assert!(errors.is_empty(), "{errors:?}");
        let r = r.unwrap();
        let w = r.weekly.as_ref().unwrap();
        assert_eq!((w.title.as_str(), w.sections.len()), ("Week of %s", 2));
        assert_eq!(w.sections[0].word("total"), "%d", "the engine's own words where the pack has none");
        assert_eq!(w.sections[1].bands, [(100.0, "Good".to_string()), (f64::NEG_INFINITY, "Bad".to_string())]);
        assert_eq!((r.tips[0].chance, r.tips[0].times), (0.25, 1));
        assert_eq!(r.stories[0].articles[0], ("@n.A_1.headline".to_string(), "@n.A_1.text".to_string()));
        assert_eq!((r.news_every, r.months.len()), (3, 12));
        assert!(r.monthly.is_none(), "a report left out is not given");
    }

    #[test]
    fn mistakes_are_named() {
        let (_, errors) = reports(
            "  weekly: {sections: [{show: gossip}]}\n  months: [Jan]\n  advice: {tips: {t: {about: moon}}}\n  \
             news: {stories: {a: {after: z, articles: []}}}\n",
        );
        for part in ["gossip", "12 names", "moon", "at least one article", "no story 'z'"] {
            assert!(errors.iter().any(|e| e.contains(part)), "{part}: {errors:?}");
        }
    }

    #[test]
    fn every_text_can_be_a_key() {
        let (r, _) = reports(
            "  weekly: {title: a, sections: [{show: score, heading: b, total: c}]}\n  \
             advice: {tips: {t: {text: d}}}\n  news: {stories: {s: {articles: [{headline: e, text: f}]}}}\n",
        );
        let mut r = r.unwrap();
        let texts: Vec<String> = r.texts_mut().into_iter().map(|(_, t)| t.clone()).collect();
        for t in ["a", "b", "c", "d", "e", "f"] {
            assert!(texts.iter().any(|x| x == t), "{t} in {texts:?}");
        }
    }
}
