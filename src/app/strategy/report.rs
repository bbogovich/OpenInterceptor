//! # The reports and message boxes over the star map
//!
//! What the campaign has to tell waits here in a queue, so that a week's report, a finished
//! module and an intercepted message of the same moment are read one after another. The front
//! of the queue is shown in its box of the skin (`dialog.report_boxes`, drawn by
//! [`crate::app::reportbox`]) until a button is pressed.
//!
//! Two things come in: the campaign's own [`Report`]s, and those plain notices the skin has a
//! box for (`transmission`). Every other notice stays in the ordinary prompt
//! ([`super::prompts`]).

use super::*;
use crate::app::reportbox::{self, Pressed, Scroll, Words};
use crate::campaign::reports::{Report, ReportKind, Row};
use crate::content::skin::{Answer, ReportBox};
use std::collections::VecDeque;

/// One box to show.
#[derive(Debug, Clone, PartialEq)]
struct Waiting {
    /// Its name among the skin's boxes.
    look: &'static str,
    /// What it is to the clock's rules (its links, whether it asks).
    kind: NoticeKind,
    title: String,
    subtitle: String,
    text: String,
    rows: Vec<Row>,
    /// The page of the archive it is about.
    page: Option<Page>,
}

/// The boxes to be read, and how the front one stands.
#[derive(Debug, Clone, Default)]
pub(super) struct Reports {
    queue: VecDeque<Waiting>,
    scroll: Scroll,
    /// The front box has been opened (and the screen it lies over, called).
    open: bool,
}

impl Reports {
    /// Whether there is something to read.
    pub(super) fn waiting(&self) -> bool {
        !self.queue.is_empty()
    }

    /// Whether the front box lies over a screen it opened and the mouse is on that screen, not
    /// on the box.
    pub(super) fn lets_read(&self, ui: &crate::app::ui::Ui, mouse: Vec2) -> bool {
        let Some((w, dialog)) = self.queue.front().filter(|_| self.open).zip(ui.skin.dialog.as_ref()) else {
            return false;
        };
        let Some((_, b)) = dialog.report_boxes.iter().find(|(n, _)| n == w.look) else { return false };
        let size = vec2(screen_width(), screen_height());
        let layout = crate::hud::Layout::new(size, Vec2::from(b.design.unwrap_or(dialog.design)));
        b.over.is_some() && !widgets::contains(layout.rect(b.rect.map(|v| v as f32)), mouse)
    }

    /// Adds a report. Modules that come on line while such a report still waits join it.
    pub(super) fn add(&mut self, r: Report) {
        let (look, kind) = r.kind.look();
        if let Some(last) = self.queue.back_mut().filter(|l| r.kind == ReportKind::Modules && l.look == look) {
            last.rows.extend(r.rows);
            return;
        }
        let Report { title, subtitle, text, rows, topic, .. } = r;
        self.queue.push_back(Waiting { look, kind, title, subtitle, text, rows, page: topic.map(Page::Topic) });
    }

    /// Adds a notice as a box with a sentence.
    pub(super) fn add_notice(&mut self, kind: NoticeKind, title: String, text: String) {
        let (subtitle, rows) = (String::new(), Vec::new());
        self.queue.push_back(Waiting { look: notice_name(kind), kind, title, subtitle, text, rows, page: None });
    }

    /// The notice added last is about this page of the archive.
    pub(super) fn leads_to(&mut self, page: Option<Page>) {
        if let Some(w) = self.queue.back_mut().filter(|w| w.kind == NoticeKind::ResearchComplete) {
            w.page = page;
        }
    }

    /// The front box has been read.
    fn next(&mut self) {
        self.queue.pop_front();
        self.scroll = Scroll::default();
        self.open = false;
    }
}

/// Whether the skin has a box of its own for this kind of notice.
pub(super) fn boxed(ctx: &AppContext, kind: NoticeKind) -> bool {
    let name = notice_name(kind);
    ctx.ui.skin.dialog.as_ref().is_some_and(|d| d.report_boxes.iter().any(|(n, _)| n == name))
}

/// Whether the campaign's screen `id` has the databank on it.
fn shows_databank(ctx: &AppContext, id: &str) -> bool {
    let of = ctx.content.rules.screens.iter().find(|s| s.id == id);
    of.is_some_and(|s| s.items.iter().any(|w| w.source.as_deref().and_then(tab_of) == Some(Tab::Databank)))
}

/// A report in plain words, for a skin that cannot draw its box.
fn plain_words(w: &Waiting) -> String {
    let rows = w.rows.iter().filter_map(|r| match r {
        Row::Text(t) | Row::Strong(t) => Some(t.clone()),
        Row::Pair { left, right, .. } => Some(format!("{left} {right}")),
        Row::Rule | Row::Blank => None,
    });
    let head = [w.subtitle.clone(), w.text.clone()];
    head.into_iter().filter(|t| !t.is_empty()).chain(rows).collect::<Vec<_>>().join("\n")
}

impl StrategyScreen {
    /// Puts a notice in its box, titled as the campaign says (`clock.notice_titles`).
    pub(super) fn box_notice(&mut self, ctx: &AppContext, def: &StrategyDef, kind: NoticeKind, text: String) {
        let title = def.clock.notice_titles.iter().find(|t| t.0 == kind);
        let title = title.map_or_else(|| "Report".into(), |t| ctx.content.text.resolve(&t.1).unwrap_or_else(|k| k));
        self.reports.add_notice(kind, title, text);
    }

    /// Opens a sample of a report (`--screen report:weekly`): what the campaign would write
    /// now, to try a pack's texts and a skin's boxes.
    pub(super) fn preview_report(&mut self, def: &StrategyDef, name: &str) {
        match self.campaign.sample_report(def, name) {
            Some(r) => {
                // (Known, so that the databank has its entry; only this preview's campaign.)
                if let Some(known) = r.topic.and_then(|t| self.campaign.known.get_mut(t)) {
                    *known = true;
                }
                self.reports.add(r);
            }
            None => {
                eprintln!(
                    "--screen: the campaign has no report '{name}' (weekly, news, monthly, modules, research, cargo)"
                )
            }
        }
    }

    /// The front box, with its buttons.
    pub(super) fn report_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> Option<Next> {
        let w = self.reports.queue.front()?.clone();
        let dialog = ctx.ui.skin.dialog.as_ref();
        let own = dialog.and_then(|d| d.report_boxes.iter().find(|(n, _)| n == w.look)).map(|(_, b)| b.clone());
        let b = own.unwrap_or_else(|| ReportBox::plain(dialog.map_or([640.0, 480.0], |d| d.design)));
        let own_screens = self.history.is_some() && !self.testbed;
        // Finished work that left nothing to read, as when a prisoner had nothing new to say.
        let pageless = w.kind == NoticeKind::ResearchComplete && w.page.is_none();
        if !self.reports.open {
            self.reports.open = true;
            // The screen it lies over, turned to what it is about.
            // (Without a page of its own the archive would open at its first, about something else.)
            if let (Some(screen), true, Some(h)) = (&b.over, own_screens && !pageless, self.history.as_mut()) {
                if ctx.content.rules.screens.iter().any(|s| &s.id == screen) {
                    h.push(screen);
                    self.entry_about = w.page;
                }
            }
        }
        let caption = |t: &str| ctx.content.text.resolve(t).unwrap_or_else(|k| k);
        let clock = &def.clock;
        let answers: Vec<String> =
            b.answers.iter().map(|a| caption(&clock.notice_buttons[if *a == Answer::Keep { 0 } else { 1 }])).collect();
        let links: Vec<_> = clock
            .notice_links
            .iter()
            .filter(|l| l.0 == w.kind && own_screens && !(pageless && shows_databank(ctx, &l.2)))
            .take(b.links.len())
            .collect();
        let labels: Vec<String> = links.iter().map(|l| caption(&l.1).to_uppercase()).collect();
        let (buttons, link_labels): (Vec<&str>, Vec<&str>) =
            (answers.iter().map(String::as_str).collect(), labels.iter().map(String::as_str).collect());
        let words = Words {
            title: &w.title,
            subtitle: &w.subtitle,
            text: &w.text,
            rows: &w.rows,
            buttons: &buttons,
            links: &link_labels,
        };
        ctx.ui.focus.layer(w.look);
        // Without a button to press (or a skin to draw one with) the plain prompt asks.
        let drawn = match buttons.is_empty() && links.is_empty() {
            true => None,
            false => reportbox::draw(&ctx.ui, &b, &words, input, &mut self.reports.scroll),
        };
        let pressed = match drawn {
            Some(p) => {
                if p.is_some() {
                    let s = &ctx.ui.skin.sounds;
                    let own = if matches!(p, Some(Pressed::Button(_))) { &s.capsule } else { &s.text_button };
                    play_ui(ctx, None, own.as_deref().or(s.text_button.as_deref()));
                }
                // Enter takes the first button there is, Esc closes the box as its last.
                let first = if buttons.is_empty() { Pressed::Link(0) } else { Pressed::Button(0) };
                let last = Pressed::Button(buttons.len().saturating_sub(1));
                p.or(input.enter.then_some(first)).or(input.escape.then_some(last))
            }
            None => {
                let chosen = ask(ctx, input, w.look, &w.title, &plain_words(&w), &["OK"]);
                chosen.map(|_| Pressed::Button(usize::MAX))
            }
        };
        match pressed {
            Some(Pressed::Button(k)) => {
                if b.answers.get(k) == Some(&Answer::Slow) {
                    self.speed = clock.on_event;
                }
                self.reports.next();
            }
            Some(Pressed::Link(k)) => {
                // Going to a screen also slows the clock, as in the original.
                self.speed = clock.on_event;
                if let (Some((_, _, screen)), Some(h)) = (links.get(k), self.history.as_mut()) {
                    h.push(screen);
                    if shows_databank(ctx, screen) {
                        self.entry_about = w.page;
                    }
                }
                self.reports.next();
            }
            None => {}
        }
        Some(Next::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(kind: ReportKind, row: &str) -> Report {
        Report {
            kind,
            title: "T".into(),
            subtitle: String::new(),
            text: "S".into(),
            rows: vec![Row::Rule, Row::Text(row.into())],
            topic: None,
        }
    }

    #[test]
    fn a_notice_of_finished_work_leads_to_its_page() {
        let mut r = Reports::default();
        r.add_notice(NoticeKind::ResearchComplete, "T".into(), "Soup".into());
        assert_eq!(r.queue[0].page, None);
        r.leads_to(Some(Page::Entry(3)));
        assert_eq!(r.queue[0].page, Some(Page::Entry(3)));
        // One about something else keeps out of it.
        r.add_notice(NoticeKind::Damage, "T".into(), "Hit".into());
        r.leads_to(Some(Page::Entry(4)));
        assert_eq!(r.queue[1].page, None);
    }

    #[test]
    fn reports_wait_in_order_and_modules_join() {
        let mut r = Reports::default();
        r.add(report(ReportKind::Weekly, "w"));
        r.add(report(ReportKind::Modules, "a"));
        r.add(report(ReportKind::Modules, "b"));
        r.add_notice(NoticeKind::Transmission, "Signal".into(), "...".into());
        r.add(report(ReportKind::Modules, "c"));
        let looks: Vec<&str> = r.queue.iter().map(|w| w.look).collect();
        assert_eq!(looks, ["weekly", "module_built", "transmission", "module_built"]);
        assert_eq!(r.queue[1].rows.len(), 4, "two modules, one box");
        r.open = true;
        r.next();
        assert!(!r.open && r.waiting() && r.queue.len() == 3);
    }

    #[test]
    fn a_report_can_be_said_in_plain_words() {
        let mut r = Reports::default();
        r.add(report(ReportKind::Weekly, "row"));
        assert_eq!(plain_words(&r.queue[0]), "S\nrow");
    }
}
