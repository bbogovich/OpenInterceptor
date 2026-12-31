//! # The condition builder
//!
//! A box over the page that makes the text of a condition. At the top stand the questions,
//! each with `not`, the group asked about and, for numbers, a comparison; they are joined all
//! by *and* or all by *or*. Below is the text they make, which can also be typed. A condition
//! the builder cannot take apart ([`crate::content::mission_edit::condition`]) is only text.
//! Whatever is made is checked by the game's own parser before it can be taken.
//!
//! Any page that asks *when* can use it: make a [`ConditionBox`], call
//! [`ConditionBox::frame`] each frame and take the text it gives back.

use super::pick::{popup, Entry, Picked, Picker};
use super::textbox::{self, TextBox};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::condition::{Simple, Vocabulary, COMPARISONS};

const BOX: [f32; 4] = [140.0, 80.0, 1000.0, 560.0];
/// The height of a question's row.
const LINE: f32 = 30.0;
/// The most questions the rows have room for; a longer condition is edited as text.
const MOST: usize = 8;
const TEXT: [f32; 4] = [164.0, 442.0, 952.0, 66.0];

/// What is being typed.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    /// The whole condition.
    Text,
    /// The distance or chance of a question.
    Amount(usize),
    /// What a question's number is compared with.
    Value(usize),
}

/// What the open list is for.
#[derive(Clone, Copy)]
enum For {
    Add,
    Query(usize),
    /// Which question, and which of its groups.
    Group(usize, usize),
    Compare(usize),
}

/// What the player did with the box in this frame.
pub(super) enum Built {
    Open,
    Cancel,
    /// The condition's text; empty for none.
    Done(String),
}

/// The box.
pub(super) struct ConditionBox {
    title: String,
    /// Which questions there are and what they may name.
    words: Vocabulary,
    text: String,
    /// The questions, if the text can be shown as them.
    simple: Option<Simple>,
    /// What the game's parser finds wrong with the text.
    error: String,
    typing: Option<(Field, TextBox)>,
    pick: Option<(For, Picker)>,
}

/// `text` as questions, if it has that shape and the rows have room.
fn shape(text: &str, words: &Vocabulary) -> Option<Simple> {
    words.split(text).filter(|s| s.terms.len() <= MOST)
}

/// The list of all questions, with their help.
fn queries(words: &Vocabulary, title: &str, now: &str) -> Picker {
    let entries = words
        .questions()
        .into_iter()
        .map(|(name, help)| Entry { value: name.to_string(), help: help.to_string() })
        .collect();
    Picker::described(title, entries, now)
}

impl ConditionBox {
    /// The box for a battle's condition, in a mission whose groups are `roles`.
    pub(super) fn new(title: &str, text: &str, roles: Vec<String>, levels: Vec<String>) -> ConditionBox {
        ConditionBox::with(title, text, Vocabulary::battle(&roles, &levels))
    }

    /// The box for a condition made of `words`' questions.
    pub(super) fn with(title: &str, text: &str, words: Vocabulary) -> ConditionBox {
        let mut out = ConditionBox {
            title: title.to_string(),
            simple: shape(text, &words),
            text: text.to_string(),
            words,
            error: String::new(),
            typing: None,
            pick: None,
        };
        out.check();
        out
    }

    pub(super) fn typing(&self) -> bool {
        self.typing.is_some()
    }

    fn check(&mut self) {
        self.error = match self.text.trim() {
            "" => String::new(),
            text => self.words.check(text).err().unwrap_or_default(),
        };
    }

    /// The questions were changed: the text follows them.
    fn rewrite(&mut self) {
        if let Some(simple) = &self.simple {
            self.text = simple.text();
        }
        self.check();
    }

    /// Puts what was typed where it belongs.
    fn put(&mut self, field: Field, typed: String) {
        match (field, self.simple.as_mut()) {
            (Field::Text, _) => {
                self.text = typed.trim().to_string();
                self.simple = shape(&self.text, &self.words);
                self.check();
            }
            (Field::Amount(i), Some(s)) => {
                if let Some(t) = s.terms.get_mut(i) {
                    t.amount = typed.trim().to_string();
                }
                self.rewrite();
            }
            (Field::Value(i), Some(s)) => {
                if let Some(c) = s.terms.get_mut(i).and_then(|t| t.compare.as_mut()) {
                    c.1 = typed.trim().to_string();
                }
                self.rewrite();
            }
            _ => {}
        }
    }

    fn picked(&mut self, what: For, word: String) {
        let Some(simple) = self.simple.as_mut() else { return };
        match what {
            For::Add => simple.terms.push(self.words.term(&word)),
            For::Query(i) => {
                if let Some(t) = simple.terms.get_mut(i) {
                    // The `not` stays, and a group of the battle.
                    let mut new = self.words.term(&word);
                    if !self.words.campaign {
                        if let (Some(old), Some(g)) = (t.groups.first(), new.groups.first_mut()) {
                            old.clone_into(g);
                        }
                    }
                    new.not = t.not;
                    *t = new;
                }
            }
            For::Group(i, k) => {
                if let Some(g) = simple.terms.get_mut(i).and_then(|t| t.groups.get_mut(k)) {
                    *g = word;
                }
            }
            For::Compare(i) => {
                if let Some(c) = simple.terms.get_mut(i).and_then(|t| t.compare.as_mut()) {
                    c.0 = word;
                }
            }
        }
        self.rewrite();
    }

    pub(super) fn frame(&mut self, ctx: &AppContext, d: &mut Drawer) -> Built {
        // While the list is open only it is worked.
        let input = d.input;
        if self.pick.is_some() {
            d.input = Default::default();
        }
        // Esc while typing ends the typing, not the box.
        if self.typing.is_some() {
            d.input.escape = false;
        }
        let had_pick = self.pick.is_some();
        ctx.ui.focus.layer("editor-condition");
        popup(d, BOX, &self.title);
        self.questions(ctx, d);
        self.text_row(ctx, d);

        d.group();
        let done = d.button([164.0, 586.0, 170.0, 36.0], "OK", self.error.is_empty() && self.typing.is_none());
        let cancel = d.button([344.0, 586.0, 170.0, 36.0], "Cancel", true) || d.input.escape;
        let clear = d.button([524.0, 586.0, 170.0, 36.0], "Clear", !self.text.is_empty() && self.typing.is_none());
        if clear {
            self.text.clear();
            self.simple = Some(Simple::default());
            self.check();
        }
        d.input = input;
        if had_pick {
            if let Some((what, mut picker)) = self.pick.take() {
                match picker.frame(ctx, d) {
                    Picked::Open => self.pick = Some((what, picker)),
                    Picked::Cancel => {}
                    Picked::Done(words) => {
                        if let Some(word) = words.into_iter().next() {
                            self.picked(what, word);
                        }
                    }
                }
            }
            return Built::Open;
        }
        match (done, cancel) {
            (true, _) => Built::Done(self.text.trim().to_string()),
            (_, true) => Built::Cancel,
            _ => Built::Open,
        }
    }

    /// A box with a word in it; whether it was pressed.
    fn word(&self, ctx: &AppContext, d: &Drawer, r: [f32; 4], word: &str) -> bool {
        d.box_of(r);
        d.text(&d.cut(word, r[2] - 10.0, 14.0), r[0] + 6.0, r[1] + r[3] * 0.5 + 5.0, 14.0, "text");
        ctx.ui.focus.spot(d.rect(r));
        d.input.clicked_in(d.rect(r))
    }

    /// A box that is typed into.
    fn typed(&mut self, ctx: &AppContext, d: &Drawer, r: [f32; 4], field: Field, now: &str) {
        match self.typing.take() {
            Some((f, mut typed)) if f == field => {
                let act = typed.keys(false);
                typed.draw(d, r);
                if act == textbox::Act::Commit || d.input.clicked && !d.input.clicked_in(d.rect(r)) {
                    self.put(field, typed.text());
                } else if act != textbox::Act::Cancel {
                    self.typing = Some((field, typed));
                }
            }
            other => {
                self.typing = other;
                if self.word(ctx, d, r, now) {
                    textbox::drain();
                    self.typing = Some((field, TextBox::new(now)));
                }
            }
        }
    }

    fn questions(&mut self, ctx: &AppContext, d: &Drawer) {
        let Some(simple) = self.simple.clone() else {
            let why = if self.words.campaign {
                "This condition has brackets, both 'and' and 'or' or arithmetic, so the builder cannot take \
                 it apart. Change it as text below, or Clear it and build a new one."
            } else {
                "This condition has brackets, both 'and' and 'or', arithmetic or a question about one member, \
                 so the builder cannot take it apart. Change it as text below, or Clear it and build a new one."
            };
            d.paragraph(why, [BOX[0] + 6.0, 130.0, 700.0, 130.0], 15.0);
            return;
        };
        let mut remove = None;
        d.group();
        for (i, term) in simple.terms.iter().enumerate() {
            let y = 130.0 + i as f32 * LINE;
            let joined = match i {
                0 => "",
                _ if simple.any => "or",
                _ => "and",
            };
            d.text(joined, 164.0, y + 17.0, 14.0, "dim");
            if self.word(ctx, d, [204.0, y, 50.0, 24.0], if term.not { "not" } else { "-" }) {
                if let Some(t) = self.simple.as_mut().and_then(|s| s.terms.get_mut(i)) {
                    t.not = !t.not;
                }
                self.rewrite();
            }
            if self.word(ctx, d, [262.0, y, 220.0, 24.0], &term.query) {
                self.pick = Some((For::Query(i), queries(&self.words, "Question", &term.query)));
            }
            let mut x = 490.0;
            for (k, group) in term.groups.iter().enumerate() {
                if self.word(ctx, d, [x, y, 170.0, 24.0], group) {
                    let title = if self.words.campaign { "Which one?" } else { "Which group?" };
                    let words = self.words.choices(&term.query, k);
                    self.pick = Some((For::Group(i, k), Picker::one(title, &words, group)));
                }
                x += 178.0;
            }
            if self.words.arguments(&term.query).is_some_and(|(_, amount)| amount) {
                self.typed(ctx, d, [x, y, 110.0, 24.0], Field::Amount(i), &term.amount);
            }
            if let Some((op, value)) = &term.compare {
                if self.word(ctx, d, [850.0, y, 60.0, 24.0], op) {
                    let words: Vec<String> = COMPARISONS.iter().map(|s| s.to_string()).collect();
                    self.pick = Some((For::Compare(i), Picker::one("Compared how?", &words, op)));
                }
                self.typed(ctx, d, [918.0, y, 120.0, 24.0], Field::Value(i), value);
            }
            if d.button([1070.0, y, 44.0, 24.0], "x", true) {
                remove = Some(i);
            }
        }
        if let (Some(i), Some(s)) = (remove, self.simple.as_mut()) {
            s.terms.remove(i);
            self.typing = None;
            self.rewrite();
        }
        if simple.terms.is_empty() {
            d.text("No condition. Add a question.", 164.0, 147.0, 14.0, "dim");
        }
        d.group();
        if d.button([164.0, 384.0, 200.0, 32.0], "Add a question", simple.terms.len() < MOST) {
            self.pick = Some((For::Add, queries(&self.words, "Add a question", "")));
        }
        let joined = if simple.any { "Any of them (or)" } else { "All of them (and)" };
        if d.button([374.0, 384.0, 240.0, 32.0], joined, simple.terms.len() > 1) {
            if let Some(s) = self.simple.as_mut() {
                s.any = !s.any;
            }
            self.rewrite();
        }
    }

    fn text_row(&mut self, ctx: &AppContext, d: &Drawer) {
        d.text("As text", TEXT[0], TEXT[1] - 6.0, 13.0, "dim");
        d.group();
        match self.typing.take() {
            Some((Field::Text, mut typed)) => {
                let act = typed.keys(false);
                typed.draw(d, TEXT);
                if act == textbox::Act::Commit || d.input.clicked && !d.input.clicked_in(d.rect(TEXT)) {
                    self.put(Field::Text, typed.text());
                } else if act != textbox::Act::Cancel {
                    self.typing = Some((Field::Text, typed));
                }
                d.text("Enter: done.  Esc: cancel.", TEXT[0], 530.0, 13.0, "dim");
            }
            other => {
                self.typing = other;
                d.box_of(TEXT);
                textbox::show(d, TEXT, &self.text);
                ctx.ui.focus.spot(d.rect(TEXT));
                if d.input.clicked_in(d.rect(TEXT)) {
                    textbox::drain();
                    self.typing = Some((Field::Text, TextBox::new(&self.text)));
                }
            }
        }
        if !self.error.is_empty() {
            let why = d.cut(&self.error, 950.0, 14.0);
            d.text(&why, TEXT[0], 556.0, 14.0, "accent");
        }
    }
}
