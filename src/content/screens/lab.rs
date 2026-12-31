//! # The bases of a research screen
//!
//! `kind: stations` lists the player's bases with the topic each one works on, as the
//! original's Research screen does: a click on a row makes that base the current one, a lamp
//! blinks beside it, and a small button stops its research. With `rows: topics` the rows are
//! the topics the current base has in hand, each with its laboratories and two keys that give
//! it one more or one fewer. The topic itself is stepped
//! through and handed to the current base by `topic(prev | next | assign)` buttons.

use super::numbers;
use crate::content::schema::{f, Field, Get, Ty};

/// `stations:` of a widget. The widget's `rect` is the first row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stations {
    /// From one row to the next, and how many rows the art has.
    pub step: f32,
    pub count: usize,
    /// Where the base's name and its topic start, from the row's corner (the text's middle).
    pub name_at: [f32; 2],
    pub topic_at: [f32; 2],
    /// Drawn on the current base's row at `plate_at` from the row's corner, or a plain bar
    /// in `bar`'s colour.
    pub chosen: Option<String>,
    pub plate_at: [f32; 2],
    pub bar: [f32; 4],
    /// Covers a row: the first picture on rows without a base; on the others they are
    /// played once, row after row, as the screen opens.
    pub cover: Vec<String>,
    /// The lamp's pictures, dark and lit, and its middle from the row's corner.
    pub lamp: Vec<String>,
    pub lamp_at: [f32; 2],
    /// The rows are the current base's topics, not the bases.
    pub topics: bool,
    /// How wide a row's two texts can be (default: to the row's end).
    pub text_width: Option<f32>,
    /// The keys that take a laboratory from a topic and give it one: `[up, pressed]`, their
    /// middles, and their hover help. Between them, the number of laboratories.
    pub less: Vec<String>,
    pub less_at: [f32; 2],
    pub less_tip: Option<String>,
    pub more: Vec<String>,
    pub more_at: [f32; 2],
    pub more_tip: Option<String>,
    pub labs_at: [f32; 2],
    /// The stop button's pictures, up and pressed, its middle, and its hover help.
    pub stop: Vec<String>,
    pub stop_at: [f32; 2],
    pub stop_tip: Option<String>,
    /// The pictures' size, a pixel in design units: 0.5 for art painted twice as fine.
    pub picture_scale: f32,
}

impl Stations {
    /// Parses `stations: {step, count, name_at, topic_at, chosen, …}`.
    pub fn parse(g: Get) -> Result<Stations, String> {
        let point = |key: &str, default: [f32; 2]| match g.node(key) {
            None => Ok(default),
            Some(n) => match numbers(n).as_deref() {
                Some([x, y]) => Ok([*x, *y]),
                _ => Err(format!("stations: {key}: expected [x, y]")),
            },
        };
        Ok(Stations {
            step: g.num("step").unwrap_or(24.0).max(4.0),
            count: g.num("count").unwrap_or(8.0).clamp(1.0, 64.0) as usize,
            name_at: point("name_at", [6.0, 7.0])?,
            topic_at: point("topic_at", [12.0, 17.0])?,
            chosen: g.str("chosen").map(str::to_string),
            plate_at: point("plate_at", [0.0, 0.0])?,
            bar: match g.nums("bar").as_deref() {
                Some([r, gg, b]) => [*r, *gg, *b, 1.0],
                Some([r, gg, b, a]) => [*r, *gg, *b, *a],
                _ => [0.0, 0.3, 0.0, 1.0],
            },
            cover: g.list("cover"),
            lamp: g.list("lamp"),
            lamp_at: point("lamp_at", [0.0, 0.0])?,
            topics: g.str("rows") == Some("topics"),
            text_width: g.num("text_width").filter(|v| *v > 0.0),
            less: g.list("less"),
            less_at: point("less_at", [0.0, 0.0])?,
            less_tip: g.str("less_tip").map(str::to_string),
            more: g.list("more"),
            more_at: point("more_at", [0.0, 0.0])?,
            more_tip: g.str("more_tip").map(str::to_string),
            labs_at: point("labs_at", [0.0, 0.0])?,
            stop: g.list("stop"),
            stop_at: point("stop_at", [0.0, 0.0])?,
            stop_tip: g.str("stop_tip").map(str::to_string),
            picture_scale: g.num("picture_scale").filter(|v| *v > 0.0).unwrap_or(1.0),
        })
    }

    /// The first row on show so that row `current` of `n` is among them.
    pub fn first(&self, current: usize, n: usize) -> usize {
        current.saturating_sub(self.count - 1).min(n.saturating_sub(self.count))
    }

    /// Which cover picture row `row` wears `step` pictures after the screen opened (`None`:
    /// it is open). Rows open one after another; a row without a base never does.
    pub fn cover_frame(&self, row: usize, has_base: bool, step: usize) -> Option<usize> {
        let n = self.cover.len();
        if n == 0 {
            return None;
        }
        if !has_base {
            return Some(0);
        }
        let k = step.saturating_sub(row * n);
        (k < n).then_some(k)
    }
}

/// The keys of `stations:`.
pub fn stations_schema() -> Vec<Field> {
    vec![
        f("step", Ty::Num, "from one row to the next (24); the widget's rect is the first row"),
        f("count", Ty::Num, "how many rows there are (8)"),
        f("name_at", Ty::Numbers(2), "the base's name, from the row's corner"),
        f("topic_at", Ty::Numbers(2), "its topic, from the row's corner"),
        f("chosen", Ty::Asset, "drawn on the current base's row (default: a plain bar)"),
        f("plate_at", Ty::Numbers(2), "where chosen and cover go, from the row's corner"),
        f("bar", Ty::List(Box::new(Ty::Num)), "the plain bar's colour, [r, g, b] or [r, g, b, a]"),
        f("cover", Ty::List(Box::new(Ty::Asset)), "covers rows without a base (the first); played once on the others"),
        f("lamp", Ty::List(Box::new(Ty::Asset)), "the lamp, [dark, lit]: it blinks where a base stands"),
        f("lamp_at", Ty::Numbers(2), "the lamp's middle, from the row's corner"),
        f("rows", Ty::Enum(&["bases", "topics"]), "what the rows are: the bases (default), or the topics the current base has in hand (research_model.topics)"),
        f("text_width", Ty::Num, "how wide a row's texts can be (default: to the row's end)"),
        f("less", Ty::List(Box::new(Ty::Asset)), "rows: topics: the key that takes a laboratory from a topic, [up, pressed]"),
        f("less_at", Ty::Numbers(2), "its middle, from the row's corner"),
        f("less_tip", Ty::Text, "its hover help, text or @key"),
        f("more", Ty::List(Box::new(Ty::Asset)), "the key that gives a topic one more, [up, pressed]"),
        f("more_at", Ty::Numbers(2), "its middle, from the row's corner"),
        f("more_tip", Ty::Text, "its hover help, text or @key"),
        f("labs_at", Ty::Numbers(2), "the number of a topic's laboratories (its middle), from the row's corner"),
        f("stop", Ty::List(Box::new(Ty::Asset)), "the button that stops a base's research, [up, pressed]"),
        f("stop_at", Ty::Numbers(2), "its middle, from the row's corner"),
        f("stop_tip", Ty::Text, "its hover help, text or @key"),
        f("picture_scale", Ty::Num, "the pictures' size (1); 0.5 for art painted twice as fine"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn rows_open_in_turn_and_empty_ones_stay_shut() {
        let doc = yaml::parse("{count: 3, cover: [a.png, b.png], lamp_at: [5, 6]}").unwrap();
        let s = Stations::parse(Get(&doc)).unwrap();
        assert_eq!((s.lamp_at, s.step), ([5.0, 6.0], 24.0));
        assert!(!s.topics);
        let of = yaml::parse("{rows: topics, more: [u.png, d.png], more_at: [7, 8], text_width: 90}").unwrap();
        let of = Stations::parse(Get(&of)).unwrap();
        assert_eq!((of.topics, of.more.len(), of.more_at, of.text_width), (true, 2, [7.0, 8.0], Some(90.0)));
        let at = |row, step| s.cover_frame(row, true, step);
        assert_eq!([at(0, 0), at(0, 1), at(0, 2)], [Some(0), Some(1), None]);
        assert_eq!([at(1, 1), at(1, 3), at(1, 4)], [Some(0), Some(1), None]);
        assert_eq!(s.cover_frame(0, false, 99), Some(0));
        assert!(Stations::parse(Get(&yaml::parse("{stop_at: [1]}").unwrap())).is_err());
    }

    #[test]
    fn the_current_base_is_always_on_show() {
        let s = Stations { count: 3, ..Default::default() };
        assert_eq!([s.first(0, 2), s.first(2, 5), s.first(3, 5), s.first(4, 5)], [0, 0, 1, 2]);
    }
}
