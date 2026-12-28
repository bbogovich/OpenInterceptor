//! # Typing
//!
//! macroquad gives characters and key presses, but no text field. [`TextBox`] is one: the
//! text, a cursor, wrapping and the usual keys. The editing itself is pure and tested; only
//! [`TextBox::keys`] reads the keyboard and [`TextBox::draw`] draws.
//!
//! **Why `Vec<char>`.** A Rust `String` is UTF-8 bytes, where the n-th letter has no fixed
//! place. A cursor that moves letter by letter is far simpler on a list of characters; the
//! text is short, and is turned back into a `String` when it is wanted.

use crate::app::widgets::draw_caret;
use crate::app::workshop::Drawer;
use macroquad::prelude::*;

/// The size of the letters in a box, in the page's units.
const SIZE: f32 = 17.0;
/// The height of a line.
const STEP: f32 = 23.0;
/// The keys that repeat while held.
const REPEATING: [KeyCode; 6] =
    [KeyCode::Backspace, KeyCode::Delete, KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down];

/// What a frame's keys ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    Stay,
    Commit,
    Cancel,
}

/// Text being typed.
pub(super) struct TextBox {
    chars: Vec<char>,
    /// The place before which the next letter goes.
    cursor: usize,
    /// The most letters it takes.
    pub limit: usize,
    /// The repeating key that is held, and when it acts next.
    held: Option<(KeyCode, f64)>,
    /// The width the text was last wrapped to, for Up and Down.
    lines: Vec<(usize, usize)>,
}

/// Throws away the characters typed so far.
pub(super) fn drain() {
    while get_char_pressed().is_some() {}
}

/// Cuts text into lines no wider than `width`: each line as the places of its first
/// character and the one after its last. Breaks at a space where there is one, and at every
/// new line. Unlike [`crate::app::widgets::wrap`] no character is lost, so that the cursor
/// can stand anywhere.
pub(super) fn layout(chars: &[char], width: f32, measure: &dyn Fn(&str) -> f32) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let (mut start, mut space) = (0, None);
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\n' {
            lines.push((start, i));
            (start, space, i) = (i + 1, None, i + 1);
            continue;
        }
        let line: String = chars[start..=i].iter().collect();
        if i > start && measure(&line) > width {
            let cut = space.map_or(i, |s: usize| s + 1);
            lines.push((start, cut));
            (start, space, i) = (cut, None, cut);
            continue;
        }
        if chars[i] == ' ' {
            space = Some(i);
        }
        i += 1;
    }
    lines.push((start, chars.len()));
    lines
}

impl TextBox {
    pub(super) fn new(text: &str) -> TextBox {
        let chars: Vec<char> = text.chars().collect();
        TextBox { cursor: chars.len(), chars, limit: 4000, held: None, lines: Vec::new() }
    }

    pub(super) fn text(&self) -> String {
        self.chars.iter().collect()
    }

    fn insert(&mut self, c: char) {
        if self.chars.len() < self.limit {
            self.chars.insert(self.cursor, c);
            self.cursor += 1;
        }
    }

    /// The line the cursor is on, as a number into `lines`.
    fn line(&self) -> usize {
        self.lines.iter().rposition(|(start, _)| *start <= self.cursor).unwrap_or(0)
    }

    /// One press of an editing key.
    fn press(&mut self, key: KeyCode) {
        match key {
            KeyCode::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.chars.remove(self.cursor);
            }
            KeyCode::Delete if self.cursor < self.chars.len() => {
                self.chars.remove(self.cursor);
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.chars.len()),
            KeyCode::Home => self.cursor = self.lines.get(self.line()).map_or(0, |l| l.0),
            KeyCode::End => {
                let n = self.line();
                let end = self.lines.get(n).map_or(self.chars.len(), |l| l.1);
                // (A wrapped line ends after its space: stay on this side of it.)
                let wrapped = self.lines.get(n + 1).is_some_and(|next| next.0 == end);
                self.cursor = end.saturating_sub(usize::from(wrapped)).min(self.chars.len());
            }
            KeyCode::Up | KeyCode::Down => {
                let n = self.line();
                let to = if key == KeyCode::Up { n.checked_sub(1) } else { Some(n + 1) };
                if let (Some(&(from, _)), Some(&(start, end))) = (self.lines.get(n), to.and_then(|t| self.lines.get(t)))
                {
                    self.cursor = (start + (self.cursor - from)).min(end);
                }
            }
            _ => {}
        }
    }

    /// Reads this frame's keys. `long`: Shift + Enter starts a new line.
    pub(super) fn keys(&mut self, long: bool) -> Act {
        let down = |a: KeyCode, b: KeyCode| is_key_down(a) || is_key_down(b);
        let command =
            down(KeyCode::LeftSuper, KeyCode::RightSuper) || down(KeyCode::LeftControl, KeyCode::RightControl);
        if command && is_key_pressed(KeyCode::V) {
            let pasted = macroquad::miniquad::window::clipboard_get().unwrap_or_default();
            pasted.chars().filter(|c| !c.is_control() || long && *c == '\n').for_each(|c| self.insert(c));
        }
        while let Some(c) = get_char_pressed() {
            // (Arrows and the like arrive as characters of a private range on macOS.)
            if !command && !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c) {
                self.insert(c);
            }
        }
        let now = get_time();
        for key in REPEATING {
            if is_key_pressed(key) {
                self.press(key);
                self.held = Some((key, now + 0.4));
            }
        }
        if let Some((key, next)) = self.held {
            if !is_key_down(key) {
                self.held = None;
            } else if now >= next {
                self.press(key);
                self.held = Some((key, now + 0.05));
            }
        }
        for key in [KeyCode::Home, KeyCode::End] {
            if is_key_pressed(key) {
                self.press(key);
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            return Act::Cancel;
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            if long && down(KeyCode::LeftShift, KeyCode::RightShift) {
                self.insert('\n');
            } else {
                return Act::Commit;
            }
        }
        Act::Stay
    }

    /// Draws the box with its cursor, scrolled so that the cursor shows.
    pub(super) fn draw(&mut self, d: &Drawer, r: [f32; 4]) {
        d.box_of(r);
        self.lines = layout(&self.chars, r[2] - 20.0, &|s| d.measure(s, SIZE));
        let fit = (((r[3] - 8.0) / STEP) as usize).max(1);
        let at = self.line();
        let first = (at + 1).saturating_sub(fit);
        for (k, &(start, end)) in self.lines.iter().enumerate().skip(first).take(fit) {
            let y = r[1] + 8.0 + (k - first) as f32 * STEP;
            let line: String = self.chars[start..end].iter().collect();
            d.text(&line, r[0] + 10.0, y + SIZE, SIZE, "text");
            if k == at {
                let before: String = self.chars[start..self.cursor.clamp(start, end)].iter().collect();
                let x = r[0] + 10.0 + d.measure(&before, SIZE);
                draw_caret(d.rect([x, y + 1.0, 2.0, SIZE + 3.0]));
            }
        }
    }
}

/// Shows text that is not being typed, wrapped and cut to the box.
pub(super) fn show(d: &Drawer, r: [f32; 4], text: &str) {
    let chars: Vec<char> = text.chars().collect();
    let lines = layout(&chars, r[2] - 20.0, &|s| d.measure(s, SIZE));
    let fit = (((r[3] - 8.0) / STEP) as usize).max(1);
    for (k, &(start, end)) in lines.iter().enumerate().take(fit) {
        let mut line: String = chars[start..end].iter().collect();
        if k + 1 == fit && lines.len() > fit {
            line = d.cut(&format!("{line} ..."), r[2] - 20.0, SIZE);
        }
        d.text(&line, r[0] + 10.0, r[1] + 8.0 + SIZE + k as f32 * STEP, SIZE, "text");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character 10 wide.
    fn m(s: &str) -> f32 {
        s.chars().count() as f32 * 10.0
    }

    #[test]
    fn no_character_is_lost_in_wrapping() {
        let chars: Vec<char> = "one two three\n\nabcdefgh ".chars().collect();
        let lines = layout(&chars, 50.0, &m);
        let texts: Vec<String> = lines.iter().map(|&(a, b)| chars[a..b].iter().collect()).collect();
        assert_eq!(texts, ["one ", "two ", "three", "", "abcde", "fgh "]);
        assert_eq!(layout(&[], 50.0, &m), [(0, 0)]);
    }

    #[test]
    fn keys_move_and_change_at_the_cursor() {
        let mut t = TextBox::new("héllo world");
        t.lines = layout(&t.chars, 60.0, &m);
        assert_eq!(t.lines.len(), 2);
        t.press(KeyCode::Home);
        assert_eq!(t.cursor, 6);
        t.press(KeyCode::Up);
        assert_eq!(t.cursor, 0);
        t.press(KeyCode::End);
        assert_eq!(t.cursor, 5, "before the space the line was wrapped at");
        t.press(KeyCode::Down);
        assert_eq!(t.cursor, 11);
        t.press(KeyCode::Backspace);
        t.press(KeyCode::Left);
        t.press(KeyCode::Delete);
        t.insert('!');
        assert_eq!(t.text(), "héllo wor!");
        t.limit = 10;
        t.insert('x');
        assert_eq!(t.text().chars().count(), 10, "no longer than allowed");
        let mut empty = TextBox::new("");
        for k in REPEATING.into_iter().chain([KeyCode::Home, KeyCode::End]) {
            empty.press(k);
        }
        assert_eq!(empty.cursor, 0);
    }
}
