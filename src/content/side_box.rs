//! # Placed boxes (`skin.dialog.boxes`)
//!
//! A prompt normally stands in the middle of the window over a darkened screen. The boxes
//! of the star map do not: an alert, a squadron's orders or a new base's price stand beside
//! the map, which stays in sight. A skin says where, by the box's name:
//!
//! ```yaml
//! dialog:
//!   boxes:
//!     alert:  {rect: [362, 104, 270, 308], frame: 3}
//!     object: {rect: [30, 10, 440, 440], frame: 2, title_font: headline, title_bar: [0.2, 0.05, 0.1, 1], capsules: yes}
//! ```
//!
//! A box the skin does not place is asked as an ordinary prompt. Drawing is
//! `app::side_box`'s work.

use super::schema::{f, Field, Get, Ty};

/// The boxes a skin can place.
pub const BOXES: [&str; 4] = ["alert", "orders", "new_base", "object"];

/// Where one box stands and how it looks.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxStyle {
    /// Design pixels: x, y, width and least height (a box with more to say grows upwards).
    pub rect: [i32; 4],
    /// The frame kit (`dialog.kits`: 1 to 3); a skin without kits draws its panel.
    pub frame: u8,
    /// From the frame to the text: left, top, right, bottom (default: the kit's own).
    pub inset: Option<[i32; 4]>,
    /// From one line of text to the next (default: a third more than the font's height).
    pub line_height: Option<i32>,
    /// The title's sheet font (default: the prompts') and its y below the box's top.
    pub title_font: Option<String>,
    pub title_y: i32,
    /// Fills a bar behind the title, as wide as the text and `title_bar_height` high.
    pub title_bar: Option<[f32; 4]>,
    pub title_bar_height: i32,
    /// The bar behind a heading, the thin lines round texts, and the headings' colour.
    pub bar: [f32; 4],
    pub line: [f32; 4],
    pub highlight: [f32; 4],
    /// The closing button is a capsule in the frame's foot instead of the last in the stack.
    pub capsules: bool,
    /// Arrowheads at the ends of the stacked buttons, in this colour.
    pub arrow: Option<[f32; 4]>,
    /// The buttons' captions in capitals.
    pub capitals: bool,
}

impl Default for BoxStyle {
    fn default() -> Self {
        BoxStyle {
            rect: [0, 0, 240, 200],
            frame: 3,
            inset: None,
            line_height: None,
            title_font: None,
            title_y: 54,
            title_bar: None,
            title_bar_height: 32,
            bar: [0.0, 0.25, 0.04, 1.0],
            line: [0.0, 0.5, 0.2, 1.0],
            highlight: [1.0, 1.0, 0.0, 1.0],
            capsules: false,
            arrow: None,
            capitals: false,
        }
    }
}

/// Exactly four whole numbers under `k`.
fn four(g: &Get, k: &str) -> Result<Option<[i32; 4]>, String> {
    match g.nums(k) {
        None => Ok(None),
        Some(v) => match v.as_slice() {
            [a, b, c, d] => Ok(Some([*a as i32, *b as i32, *c as i32, *d as i32])),
            _ => Err(format!("{k}: expected four numbers")),
        },
    }
}

impl BoxStyle {
    /// Reads one box.
    pub fn parse(g: Get) -> Result<BoxStyle, String> {
        let d = BoxStyle::default();
        let colour = |k: &str| -> Result<Option<[f32; 4]>, String> {
            match g.nums(k).as_deref() {
                None => Ok(None),
                Some([r, gr, b]) => Ok(Some([*r, *gr, *b, 1.0])),
                Some([r, gr, b, a]) => Ok(Some([*r, *gr, *b, *a])),
                Some(_) => Err(format!("{k}: expected [r, g, b] or [r, g, b, a]")),
            }
        };
        let rect = four(&g, "rect")?.ok_or("rect: missing")?;
        if rect[2] < 60 || rect[3] < 40 {
            return Err("rect: at least 60 by 40".into());
        }
        Ok(BoxStyle {
            rect,
            frame: g.num("frame").map_or(d.frame, |v| v.clamp(0.0, 3.0) as u8),
            inset: four(&g, "inset")?,
            line_height: g.num("line_height").map(|v| v.max(4.0) as i32),
            title_font: g.str("title_font").map(str::to_string),
            title_y: g.num("title_y").map_or(d.title_y, |v| v as i32),
            title_bar: colour("title_bar")?,
            title_bar_height: g.num("title_bar_height").map_or(d.title_bar_height, |v| v.max(0.0) as i32),
            bar: colour("bar")?.unwrap_or(d.bar),
            line: colour("line")?.unwrap_or(d.line),
            highlight: colour("highlight")?.unwrap_or(d.highlight),
            capsules: g.bool("capsules").unwrap_or(false),
            arrow: colour("arrow")?,
            capitals: g.bool("capitals").unwrap_or(false),
        })
    }

    /// The keys, for the schema.
    pub fn schema() -> Vec<Field> {
        let colour = || Ty::List(Box::new(Ty::Num));
        let one = vec![
            f("rect", Ty::Numbers(4), "x, y, width and least height, design pixels"),
            f("frame", Ty::Num, "the frame kit, 1 to 3 (3)"),
            f("inset", Ty::Numbers(4), "from the frame to the text: left, top, right, bottom"),
            f("line_height", Ty::Num, "from one line of text to the next (a third more than the font's height)"),
            f("title_font", Ty::Name, "a sheet font of this skin for the title"),
            f("title_y", Ty::Num, "the title's y below the box's top (54)"),
            f("title_bar", colour(), "a bar behind the title, RGBA"),
            f("title_bar_height", Ty::Num, "its height (32)"),
            f("bar", colour(), "the bar behind a heading, RGBA"),
            f("line", colour(), "the lines round and between texts, RGBA"),
            f("highlight", colour(), "headings and names, RGBA (yellow)"),
            f("capsules", Ty::Bool, "the closing button is a capsule in the frame's foot"),
            f("arrow", colour(), "arrowheads at the ends of the stacked buttons, RGBA"),
            f("capitals", Ty::Bool, "the buttons' captions in capitals"),
        ];
        BOXES.iter().map(|b| f(b, Ty::Struct(one.clone()), "a box of the star map, placed beside it")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_needs_a_place_and_keeps_the_defaults() {
        let read = |t: &str| BoxStyle::parse(Get(&crate::formats::yaml::parse(t).unwrap()));
        let b = read("rect: [362, 104, 270, 308]\nbar: [0, 1, 0]\n").unwrap();
        assert_eq!((b.rect, b.frame, b.bar), ([362, 104, 270, 308], 3, [0.0, 1.0, 0.0, 1.0]));
        assert!(!b.capsules && b.inset.is_none());
        assert!(read("frame: 2\n").unwrap_err().contains("rect"));
        assert!(read("rect: [1, 2, 3]\n").unwrap_err().contains("four"));
        assert!(read("rect: [0, 0, 100, 100]\nline: [1]\n").unwrap_err().contains("line"));
    }
}
