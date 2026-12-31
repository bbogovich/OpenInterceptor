//! # The Campaign page of a mission
//!
//! At the left the ways the campaign can offer the mission, in the middle when it does and
//! what the player must have by then, at the right what belongs to the way chosen (the
//! enemy's approach, the message, the chapter), and below the whole in a few plain sentences.
//! What the values are and what a change does to the mission is worked out by
//! [`crate::content::mission_edit::offer`]; this module draws them and holds what is open
//! over the page ([`Popup`]).
//!
//! As on the [Goals page](super::goals), a frame has two calls: [`CampaignPage::page`] draws
//! the page, and [`CampaignPage::popup`], after everything else is drawn, whatever lies over
//! it.

use super::condition::{Built, ConditionBox};
use super::groups::value_box;
use super::map::Ground;
use super::pick::{popup, Entry, Picked, Picker};
use super::textbox::{self, TextBox};
use crate::app::widgets::{contains, Input};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::offer::{self, By, Control, Key, Lists, Suggestion, KEYS, WAYS};
use crate::content::mission_edit::{Change, Doc, Library};
use crate::formats::yaml::Node;
use macroquad::prelude::draw_rectangle;

// The three panels, the summary below them and the line of help beside the Back button.
const HOW: [f32; 4] = [40.0, 142.0, 320.0, 404.0];
const WHEN: [f32; 4] = [368.0, 142.0, 408.0, 404.0];
const MORE: [f32; 4] = [784.0, 142.0, 456.0, 404.0];
const SUMMARY: [f32; 4] = [40.0, 552.0, 1200.0, 70.0];
const HELP: [f32; 4] = [260.0, 632.0, 980.0, 36.0];
/// The height of a row, and the size of its letters.
const ROW: f32 = 22.0;
const SIZE: f32 = 12.0;
/// Where the first row of values stands, and how wide the labels are.
const TOP: f32 = 176.0;
const LABEL: f32 = 112.0;
/// The box over the page that asks before values are lost, or shows what is suggested.
const ASK: [f32; 4] = [340.0, 130.0, 600.0, 460.0];
/// How many lost values it has room to name.
const LOST: usize = 19;

/// What lies over the page.
enum Popup {
    One(Key, Picker),
    Several(Key, Picker),
    Condition(Box<ConditionBox>),
    /// Another way of offering would lose these values.
    Change(Vec<Change>, Vec<String>),
    Suggest(Vec<Suggestion>),
}

/// What of the engine's half is worked out for the mission as it stands.
#[derive(Default)]
struct Engine {
    suggested: Vec<Suggestion>,
    journey: Option<offer::Journey>,
}

/// The state of the page.
#[derive(Default)]
pub(super) struct CampaignPage {
    typing: Option<(Key, TextBox)>,
    popup: Option<Popup>,
    /// The popup was opened in this frame: the press that opened it is not for it.
    fresh: bool,
    /// The pack's names, gathered once.
    lists: Option<Lists>,
    /// Where the campaign's rules name the mission, read once.
    named: Option<Vec<String>>,
    /// The engine's answers, and the [`Doc::revision`] they belong to.
    engine: Option<(u64, Engine)>,
    /// Where the box of what is typed stands.
    at: [f32; 4],
}

/// The value box of row `i` of a panel.
fn row_box(panel: [f32; 4], i: usize) -> [f32; 4] {
    [panel[0] + LABEL + 12.0, TOP + i as f32 * ROW, panel[2] - LABEL - 24.0, ROW - 3.0]
}

/// Draws `words` wrapped into `r`, at most as many lines as fit; the last one cut.
fn wrapped(d: &Drawer, words: &str, r: [f32; 4], size: f32, role: &str) {
    let chars: Vec<char> = words.chars().collect();
    let lines = textbox::layout(&chars, r[2], &|s| d.measure(s, size));
    let step = size * 1.3;
    let fit = ((r[3] / step) as usize).max(1);
    for (k, &(start, end)) in lines.iter().enumerate().take(fit) {
        let mut line: String = chars[start..end].iter().collect();
        if k + 1 == fit && lines.len() > fit {
            line = d.cut(&format!("{line} ..."), r[2], size);
        }
        d.text(&line, r[0], r[1] + size + k as f32 * step, size, role);
    }
}

/// What the box of `key` shows, and whether that is only what is done anyway.
fn shown(lists: &Lists, mission: &Node, id: &str, key: Key, by: By) -> (String, bool) {
    let name = |list: &[(String, String)], id: &str| {
        list.iter().find(|p| p.0.eq_ignore_ascii_case(id)).map_or(id.to_string(), |p| p.1.clone())
    };
    let words = |value: &str| match key {
        Key::Faction => name(&lists.factions, value),
        Key::From if lists.stars.iter().any(|s| s.0 == value) => name(&lists.stars, value),
        Key::From => name(&lists.factions, value),
        Key::To => name(&lists.places, &name(&lists.stars, value)),
        Key::EnRoute if value == id => "this mission".to_string(),
        Key::EnRoute => name(&lists.missions, value),
        Key::Research => value.split(", ").map(|v| name(&lists.topics, v)).collect::<Vec<_>>().join(", "),
        Key::Items => value.split(", ").map(|v| name(&lists.items, v)).collect::<Vec<_>>().join(", "),
        _ => value.to_string(),
    };
    if offer::locked(mission, key) {
        return ("written in another form: see the file".into(), true);
    }
    // (The file's 99 for "no last month" is not a month anybody means.)
    if key == Key::ToMonth && offer::text(mission, key).as_deref() == Some("99") {
        return ("no end".into(), true);
    }
    if let Some(written) = offer::text(mission, key) {
        return (words(&written), false);
    }
    let usual = offer::default_of(key, by, lists, mission, id);
    let usual = match (key, usual) {
        (Key::ToMonth, _) => "no end".into(),
        (Key::Requires, _) => "always".into(),
        (Key::Research | Key::Items, _) => "none".into(),
        (Key::Craft | Key::Pilots, _) => "none needed".into(),
        (Key::Tech, _) => "any".into(),
        (Key::From, _) => "anywhere".into(),
        (Key::Jumps, _) => "not said".into(),
        (_, Some(v)) => words(&v),
        (_, None) => "not said".into(),
    };
    (usual, true)
}

impl CampaignPage {
    /// Something lies over the page.
    pub(super) fn modal(&self) -> bool {
        self.popup.is_some()
    }

    pub(super) fn typing(&self) -> bool {
        self.typing.is_some() || matches!(&self.popup, Some(Popup::Condition(c)) if c.typing())
    }

    fn open(&mut self, popup: Popup) {
        textbox::drain();
        self.popup = Some(popup);
        self.fresh = true;
    }

    fn gather(&mut self, library: &Library, ground: &Ground, id: &str) -> (Lists, Vec<String>) {
        let lists = self.lists.take().unwrap_or_else(|| Lists::from(ground.rules()));
        let named = self.named.take().unwrap_or_else(|| offer::named_by(library, id));
        (lists, named)
    }

    /// The page itself.
    pub(super) fn page(
        &mut self,
        ctx: &AppContext,
        d: &mut Drawer,
        doc: &mut Doc,
        library: &Library,
        ground: &Ground,
        message: &mut String,
    ) {
        let input = d.input;
        if self.modal() {
            d.input = Input::default();
        }
        let (lists, named) = self.gather(library, ground, &doc.id);
        // What was typed takes effect before anything else is pressed.
        self.commit(d, doc, library, &lists, message);
        if self.engine.as_ref().is_none_or(|(revision, _)| *revision != doc.revision()) {
            let mission = offer::resolved(doc, library);
            let engine = Engine {
                suggested: offer::suggest_ready(ground.rules(), &doc.id),
                journey: offer::journey_of(ground.rules(), &mission),
            };
            self.engine = Some((doc.revision(), engine));
        }
        let mission = offer::resolved(doc, library);
        let way = offer::way(&mission);
        let mut help = String::new();
        self.ways(d, &mission, &way, &lists, &named);
        d.panel(WHEN);
        if matches!(way, Ok(Some(_))) {
            d.panel(MORE);
        }
        match way {
            Ok(Some(by)) => {
                self.when(ctx, d, doc, library, &mission, by, &lists, message, &mut help);
                self.more(ctx, d, doc, library, &mission, by, &lists, message, &mut help);
            }
            Ok(None) => {
                d.text("When", WHEN[0] + 26.0, WHEN[1] + 24.0, 16.0, "accent");
                let why = "Choose at the left how the campaign offers the mission. Until then it is flown only \
                           from the Launcher and in the simulator.";
                wrapped(d, why, [WHEN[0] + 16.0, TOP, WHEN[2] - 32.0, 100.0], 13.0, "dim");
            }
            Err(ref e) => {
                d.text("Written by hand", WHEN[0] + 26.0, WHEN[1] + 24.0, 16.0, "accent");
                let why = format!("{e}. The page leaves it as it is.");
                wrapped(d, &why, [WHEN[0] + 16.0, TOP, WHEN[2] - 32.0, 200.0], 13.0, "text");
            }
        }
        d.box_of(SUMMARY);
        let summary = offer::summary(&mission, &doc.id, &lists);
        let inside = [SUMMARY[0] + 24.0, SUMMARY[1] + 8.0, SUMMARY[2] - 48.0, SUMMARY[3] - 12.0];
        wrapped(d, &summary, inside, 13.0, "text");
        self.draw_typed(d, doc, library);
        wrapped(d, &help, HELP, SIZE, "dim");
        self.lists = Some(lists);
        self.named = Some(named);
        d.input = input;
    }

    fn commit(&mut self, d: &Drawer, doc: &mut Doc, library: &Library, lists: &Lists, message: &mut String) {
        let Some((key, mut typed)) = self.typing.take() else { return };
        let act = typed.keys(false);
        if act == textbox::Act::Cancel {
            message.clear();
            return;
        }
        if act != textbox::Act::Commit && !(d.input.clicked && !d.input.clicked_in(d.rect(self.at))) {
            self.typing = Some((key, typed));
            return;
        }
        let mission = offer::resolved(doc, library);
        // Unchanged words are not written: a default spelt out by hand stays spelt out.
        if offer::text(&mission, key).unwrap_or_default() == typed.text().trim() {
            message.clear();
            return;
        }
        match offer::set(&mission, &doc.id, lists, key, &typed.text()) {
            Ok(changes) => {
                offer::apply(doc, library, &changes);
                message.clear();
            }
            Err(e) => {
                *message = e;
                self.typing = Some((key, typed));
            }
        }
    }

    fn draw_typed(&mut self, d: &Drawer, doc: &Doc, library: &Library) {
        // (An undo may have taken the offer away, or made it another way.)
        if let Some((key, _)) = &self.typing {
            let still = offer::way(&offer::resolved(doc, library)).ok().flatten().is_some_and(|by| key.applies(by));
            if !still {
                self.typing = None;
            }
        }
        let at = self.at;
        let Some((_, typed)) = &mut self.typing else { return };
        let [x, y, w, h] = d.rect(at);
        draw_rectangle(x, y, w, h, macroquad::prelude::BLACK);
        typed.draw(d, at);
    }

    /// The left panel: the ways of offering, and where the campaign names the mission already.
    fn ways(&mut self, d: &Drawer, mission: &Node, way: &Result<Option<By>, String>, lists: &Lists, named: &[String]) {
        d.panel(HOW);
        d.text("How it is offered", HOW[0] + 26.0, HOW[1] + 24.0, 16.0, "accent");
        d.group();
        let x = HOW[0] + 14.0;
        let wide = HOW[2] - 28.0;
        for (i, (by, label, experience)) in WAYS.into_iter().enumerate() {
            let y = HOW[1] + 34.0 + i as f32 * 56.0;
            let r = [x, y, wide, 22.0];
            let chosen = way.as_ref().is_ok_and(|w| *w == by);
            if d.button(r, label, way.is_ok() && self.typing.is_none()) && !chosen {
                let (changes, dropped) = offer::change_way(mission, by);
                // [`CampaignPage::popup`] asks first where something would be lost.
                self.open(Popup::Change(changes, dropped));
            }
            if chosen {
                d.mark(r);
            }
            wrapped(d, experience, [x + 2.0, y + 24.0, wide - 4.0, 30.0], 11.0, if chosen { "text" } else { "dim" });
        }
        let y = HOW[1] + 34.0 + 5.0 * 56.0 + 2.0;
        let room = [x, y, wide, HOW[1] + HOW[3] - y - 8.0];
        if !lists.campaign {
            wrapped(d, "This pack has no campaign, so nothing here would happen.", room, 11.0, "accent");
        } else if !named.is_empty() {
            let offered = matches!(way, Ok(Some(_)));
            let both = if offered { "It comes up in both ways." } else { "An offer makes it come up in both ways." };
            d.text(&d.cut(both, wide, 11.0), x, y + 11.0, 11.0, "accent");
            let list = format!("The campaign's rules name it already: {}.", named.join("; "));
            wrapped(d, &list, [x, y + 16.0, wide, room[3] - 16.0], 11.0, "dim");
        }
    }

    /// One row: its label, its box and what a press on it does.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        mission: &Node,
        by: By,
        lists: &Lists,
        key: Key,
        (label_x, v): (f32, [f32; 4]),
        message: &mut String,
        help: &mut String,
    ) {
        d.text(key.label(), label_x, v[1] + 14.0, SIZE, "dim");
        let (value, usual) = shown(lists, mission, &doc.id, key, by);
        if contains(d.rect([label_x, v[1], v[0] + v[2] - label_x, v[3]]), d.input.mouse) {
            *help = format!("{}  Now: {value}", key.help());
        }
        let locked = offer::locked(mission, key);
        let tall = v[3] > ROW;
        let pressed = if tall {
            // A few lines, in the same letters as the other boxes.
            d.box_of(v);
            let colour = if usual || locked { "dim" } else { "text" };
            wrapped(d, &value, [v[0] + 5.0, v[1] + 2.0, v[2] - 10.0, v[3] - 4.0], SIZE, colour);
            ctx.ui.focus.spot(d.rect(v));
            d.input.clicked_in(d.rect(v)) && !locked
        } else {
            value_box(ctx, d, v, &value, usual, locked)
        };
        if !pressed || self.typing.is_some() {
            return;
        }
        let now = offer::text(mission, key).unwrap_or_default();
        match key.control() {
            Control::Typed => {
                textbox::drain();
                self.at = [v[0], v[1] - 3.0, v[2], v[3].max(30.0)];
                self.typing = Some((key, TextBox::new(&now)));
            }
            Control::Toggle => {
                let on = if usual { value == "yes" } else { now == "yes" || now == "true" };
                match offer::set(mission, &doc.id, lists, key, if on { "no" } else { "yes" }) {
                    Ok(changes) => offer::apply(doc, library, &changes),
                    Err(e) => *message = e,
                }
            }
            Control::Condition => {
                let words = lists.vocabulary.clone();
                let title = "Offered only if this holds";
                self.open(Popup::Condition(Box::new(ConditionBox::with(title, &now, words))));
            }
            Control::Pick | Control::Several => {
                let entries: Vec<Entry> = lists
                    .options(mission, &doc.id, key)
                    .into_iter()
                    .map(|(value, help)| Entry { value, help })
                    .collect();
                if entries.is_empty() {
                    *message = format!("{}: the pack has nothing to choose from", key.label());
                } else if key.control() == Control::Several {
                    let marked = offer::list(mission, key);
                    self.open(Popup::Several(key, Picker::marking(key.label(), entries, marked)));
                } else {
                    // (What is chosen now, or what stands for leaving it out.)
                    let usual = offer::default_of(key, by, lists, mission, &doc.id);
                    let now = if now.is_empty() { usual.unwrap_or_default() } else { now };
                    self.open(Popup::One(key, Picker::described(key.label(), entries, &now)));
                }
            }
        }
    }

    /// The middle panel: how often, when, and what the player must have.
    #[allow(clippy::too_many_arguments)]
    fn when(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        mission: &Node,
        by: By,
        lists: &Lists,
        message: &mut String,
        help: &mut String,
    ) {
        d.text("When", WHEN[0] + 26.0, WHEN[1] + 24.0, 16.0, "accent");
        d.group();
        let keys = KEYS.into_iter().filter(|k| {
            use Key::*;
            let here = matches!(
                k,
                Every
                    | Chance
                    | FromMonth
                    | ToMonth
                    | Requires
                    | Research
                    | Items
                    | Craft
                    | Pilots
                    | Tech
                    | Lost
                    | Won
                    | Rest
            );
            here && k.applies(by)
        });
        let mut i = 0;
        for key in keys {
            let at = (WHEN[0] + 12.0, row_box(WHEN, i));
            self.row(ctx, d, doc, library, mission, by, lists, key, at, message, help);
            i += 1;
        }
        let mut y = TOP + i as f32 * ROW + 4.0;
        d.group();
        if d.button([WHEN[0] + LABEL + 12.0, y, 120.0, 22.0], "Suggest", self.typing.is_none()) {
            let lines = self.engine.as_ref().map(|(_, e)| e.suggested.clone()).unwrap_or_default();
            if lines.is_empty() {
                *message = "It asks for nothing special: what the player starts with will do.".into();
            } else {
                self.open(Popup::Suggest(lines));
            }
        }
        y += 28.0;
        let note = match by {
            By::Contact | By::Place if lists.tempo => {
                "This campaign plans the enemy's attacks by the month. This one shares them: the chance is its \
                 weight in the draw, and 'Tried every' is not used."
            }
            By::Chapter => "A chapter has no dice: it comes when the one before it is done and this holds.",
            _ => "Each try that succeeds offers it, if all of the above holds.",
        };
        wrapped(d, note, [WHEN[0] + 12.0, y, WHEN[2] - 24.0, WHEN[1] + WHEN[3] - y - 6.0], 11.0, "dim");
    }

    /// The right panel: what belongs to the way chosen.
    #[allow(clippy::too_many_arguments)]
    fn more(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        mission: &Node,
        by: By,
        lists: &Lists,
        message: &mut String,
        help: &mut String,
    ) {
        let (title, keys): (&str, &[Key]) = {
            use Key::*;
            match by {
                By::Contact => {
                    ("Seen coming", &[Faction, Name, Sighted, From, Jumps, To, Speed, Known, EnRoute, Strikes])
                }
                By::Place => ("The place", &[Faction, Name, Sighted, To, Known, Stays]),
                By::Message => ("The message", &[CardTitle, CardText, Waits]),
                By::Chapter => ("The chapter", &[CardTitle, CardText, Arc, Behind]),
            }
        };
        d.text(title, MORE[0] + 26.0, MORE[1] + 24.0, 16.0, "accent");
        d.group();
        let mut y = TOP;
        for &key in keys {
            // Words the player reads get room for a few lines.
            let tall = match key {
                Key::CardText => 130.0,
                Key::Sighted => 52.0,
                _ => ROW - 3.0,
            };
            let mut v = row_box(MORE, 0);
            (v[1], v[3]) = (y, tall);
            self.row(ctx, d, doc, library, mission, by, lists, key, (MORE[0] + 12.0, v), message, help);
            y += tall + 3.0;
        }
        let journey = self.engine.as_ref().and_then(|(_, e)| e.journey);
        if let Some(journey) = journey.filter(|_| by == By::Contact) {
            let line = offer::journey_words(&journey);
            wrapped(d, &line, [MORE[0] + 12.0, y + 6.0, MORE[2] - 24.0, 40.0], 13.0, "accent");
        }
    }

    /// Whatever lies over the page; drawn after everything else.
    pub(super) fn popup(
        &mut self,
        ctx: &AppContext,
        d: &mut Drawer,
        doc: &mut Doc,
        library: &Library,
        ground: &Ground,
        message: &mut String,
    ) {
        let Some(open) = self.popup.take() else { return };
        let input = d.input;
        if std::mem::take(&mut self.fresh) {
            d.input = Input::default();
        }
        let (lists, named) = self.gather(library, ground, &doc.id);
        let mission = offer::resolved(doc, library);
        let id = doc.id.clone();
        let mut set = |doc: &mut Doc, key: Key, words: &str| match offer::set(&mission, &id, &lists, key, words) {
            Ok(changes) => {
                offer::apply(doc, library, &changes);
                message.clear();
            }
            Err(e) => *message = e,
        };
        // What stays open is put back.
        self.popup = match open {
            Popup::One(key, mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::One(key, picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    if let Some(word) = words.first() {
                        set(doc, key, word);
                    }
                    None
                }
            },
            Popup::Several(key, mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::Several(key, picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    set(doc, key, &words.join(", "));
                    None
                }
            },
            Popup::Condition(mut boxed) => match boxed.frame(ctx, d) {
                Built::Open => Some(Popup::Condition(boxed)),
                Built::Cancel => None,
                Built::Done(text) => {
                    set(doc, Key::Requires, &text);
                    None
                }
            },
            // (Nothing to lose: it is done without a question.)
            Popup::Change(changes, dropped) if dropped.is_empty() => {
                offer::apply(doc, library, &changes);
                None
            }
            Popup::Change(changes, dropped) => {
                ctx.ui.focus.layer("editor-offer");
                popup(d, ASK, "These values would be lost");
                for (k, line) in dropped.iter().take(LOST).enumerate() {
                    let y = ASK[1] + 62.0 + k as f32 * 16.0;
                    d.text(&d.cut(line, ASK[2] - 48.0, SIZE), ASK[0] + 24.0, y, SIZE, "text");
                }
                if dropped.len() > LOST {
                    let rest = format!("and {} more", dropped.len() - LOST);
                    d.text(&rest, ASK[0] + 24.0, ASK[1] + 62.0 + LOST as f32 * 16.0, SIZE, "text");
                }
                d.text("Undo brings them back.", ASK[0] + 24.0, ASK[1] + 396.0, 13.0, "dim");
                d.group();
                let yes = d.button([ASK[0] + 24.0, ASK[1] + 410.0, 170.0, 34.0], "Change", true);
                let no = d.button([ASK[0] + 204.0, ASK[1] + 410.0, 170.0, 34.0], "Keep", true) || d.input.escape;
                if yes {
                    offer::apply(doc, library, &changes);
                }
                (!yes && !no).then_some(Popup::Change(changes, dropped))
            }
            Popup::Suggest(lines) => {
                ctx.ui.focus.layer("editor-suggest");
                popup(d, ASK, "What the player should have");
                for (k, s) in lines.iter().take(6).enumerate() {
                    let y = ASK[1] + 60.0 + k as f32 * 56.0;
                    let head = format!("{}: {}", s.key, s.value);
                    d.text(&d.cut(&head, ASK[2] - 48.0, 13.0), ASK[0] + 24.0, y, 13.0, "text");
                    // (Two lines: the reasons are whole sentences.)
                    wrapped(d, &s.why, [ASK[0] + 24.0, y + 5.0, ASK[2] - 48.0, 30.0], 11.0, "dim");
                }
                if lines.is_empty() {
                    d.text("The mission needs nothing special.", ASK[0] + 24.0, ASK[1] + 66.0, 13.0, "text");
                }
                d.group();
                let take = d.button([ASK[0] + 24.0, ASK[1] + 410.0, 170.0, 34.0], "Take these", !lines.is_empty());
                let no = d.button([ASK[0] + 204.0, ASK[1] + 410.0, 170.0, 34.0], "Cancel", true) || d.input.escape;
                if take {
                    offer::apply(doc, library, &offer::take_suggestions(&mission, &lines));
                }
                (!take && !no).then_some(Popup::Suggest(lines))
            }
        };
        self.lists = Some(lists);
        self.named = Some(named);
        d.input = input;
    }
}
