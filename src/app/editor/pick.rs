//! # Choosing from a list
//!
//! A [`Picker`] is a box over the page with a list: one entry is picked, or several are
//! marked. Every "which one?" of the Groups page and the condition builder goes through it,
//! so that they all work the same with mouse and keys. It knows nothing of missions: it is
//! given words and gives words back.

use super::super::widgets::ListView;
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use macroquad::prelude::*;

const BOX: [f32; 4] = [340.0, 80.0, 600.0, 560.0];
const LIST: [f32; 4] = [360.0, 128.0, 560.0, 390.0];

/// One entry: what is given back, and what is said about it below the list.
pub(super) struct Entry {
    pub value: String,
    pub help: String,
}

/// The box.
pub(super) struct Picker {
    title: String,
    entries: Vec<Entry>,
    /// Several may be marked.
    several: bool,
    marked: Vec<String>,
    list: ListView,
}

/// What the player did with the box in this frame.
pub(super) enum Picked {
    Open,
    Cancel,
    /// The chosen words: one, or all that are marked, in the order they were marked.
    Done(Vec<String>),
}

/// Dims what is behind a box and draws its panel and title. Every popup starts with this.
pub(super) fn popup(d: &Drawer, r: [f32; 4], title: &str) {
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.6));
    d.panel(r);
    d.text(&d.cut(title, r[2] - 48.0, 20.0), r[0] + 24.0, r[1] + 34.0, 20.0, "accent");
}

impl Picker {
    fn new(title: &str, entries: Vec<Entry>, marked: Vec<String>, several: bool) -> Picker {
        let at = entries.iter().position(|e| marked.iter().any(|m| m.eq_ignore_ascii_case(&e.value)));
        Picker { title: title.to_string(), entries, several, marked, list: ListView::at(at.unwrap_or(0)) }
    }

    /// Picks one of `words`; `now` is selected at first.
    pub(super) fn one(title: &str, words: &[String], now: &str) -> Picker {
        let entries = words.iter().map(|w| Entry { value: w.clone(), help: String::new() }).collect();
        Picker::new(title, entries, vec![now.to_string()], false)
    }

    /// Picks one of entries that have help texts.
    pub(super) fn described(title: &str, entries: Vec<Entry>, now: &str) -> Picker {
        Picker::new(title, entries, vec![now.to_string()], false)
    }

    /// Marks any number of entries that have help texts. Marked words the list does not have
    /// are kept in it.
    pub(super) fn marking(title: &str, mut entries: Vec<Entry>, marked: Vec<String>) -> Picker {
        for m in &marked {
            if !entries.iter().any(|e| e.value.eq_ignore_ascii_case(m)) {
                entries.push(Entry { value: m.clone(), help: String::new() });
            }
        }
        Picker::new(title, entries, marked, true)
    }

    /// Marks any number of `words`. Marked words the list does not have are kept in it.
    pub(super) fn several(title: &str, words: &[String], marked: Vec<String>) -> Picker {
        let mut all = words.to_vec();
        all.extend(marked.iter().filter(|m| !words.iter().any(|w| w.eq_ignore_ascii_case(m))).cloned());
        let entries = all.into_iter().map(|value| Entry { value, help: String::new() }).collect();
        Picker::new(title, entries, marked, true)
    }

    fn is_marked(&self, value: &str) -> bool {
        self.marked.iter().any(|m| m.eq_ignore_ascii_case(value))
    }

    fn toggle(&mut self, value: &str) {
        if self.is_marked(value) {
            self.marked.retain(|m| !m.eq_ignore_ascii_case(value));
        } else {
            self.marked.push(value.to_string());
        }
    }

    pub(super) fn frame(&mut self, ctx: &AppContext, d: &Drawer) -> Picked {
        ctx.ui.focus.layer("editor-pick");
        popup(d, BOX, &self.title);
        let rows: Vec<(String, String, &str)> = self
            .entries
            .iter()
            .map(|e| {
                let mark = if self.several && self.is_marked(&e.value) { "x" } else { "" };
                (e.value.clone(), mark.to_string(), "text")
            })
            .collect();
        d.group();
        let again = d.list(LIST, &rows, &mut self.list, 0);
        let chosen = self.entries.get(self.list.selected).map(|e| (e.value.clone(), e.help.clone()));
        if let Some((_, help)) = &chosen {
            d.paragraph(help, [LIST[0] - 8.0, 506.0, LIST[2] + 16.0, 80.0], 13.0);
        }
        let value = chosen.map(|(v, _)| v);
        d.group();
        let ok = d.button([364.0, 588.0, 170.0, 36.0], "OK", value.is_some() || self.several);
        let cancel = d.button([544.0, 588.0, 170.0, 36.0], "Cancel", true) || d.input.escape;
        let mark = self.several && d.button([744.0, 588.0, 170.0, 36.0], "Mark / unmark", value.is_some());
        if cancel {
            return Picked::Cancel;
        }
        match value {
            Some(v) if self.several => {
                if again || mark {
                    self.toggle(&v);
                }
                if ok {
                    return Picked::Done(self.marked.clone());
                }
            }
            Some(v) if ok || again => return Picked::Done(vec![v]),
            _ if ok && self.several => return Picked::Done(self.marked.clone()),
            _ => {}
        }
        Picked::Open
    }
}
