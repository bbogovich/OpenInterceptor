//! # Boxes of facts and stat bars
//!
//! Two small widgets for screens such as the original's Equipment & Personnel: `kind: facts`
//! writes a column of headings with live values under them, and `kind: stats` draws a row of
//! ticks for each of a pilot's stats. Which facts, in which words, is the pack's.

use crate::content::schema::{f, Field, Get, Ty};

/// One heading of a `facts` box and what stands under it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fact {
    /// The heading, text or `@key`, underlined. Empty: the value alone, on one line.
    pub title: String,
    /// The live value under it (a `value` widget's name); none: `text` as it is.
    pub value: Option<String>,
    /// The words round the value, `%s` or `%d` standing for it (none: the value alone).
    pub text: Option<String>,
    /// Said instead of a value of 0.
    pub zero: Option<String>,
    /// Shown only while a `craft` or an `item` is chosen in the list.
    pub when: Option<String>,
    /// From this line to the next, where it is not the box's `step`.
    pub step: Option<f32>,
}

/// `facts:` of a widget: the headings in order, and how they are set.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    /// The first line, over the headings: text, `@key`, or a value's name as `{name}`.
    pub title: Option<String>,
    /// From the box's top to the middle of the title, and to that of the first heading.
    pub top: f32,
    pub first: f32,
    /// From one line to the next.
    pub step: f32,
    /// Values this far in from their headings (left aligned boxes).
    pub indent: f32,
    /// Values stand this far right of their headings, on the same line, which is then not
    /// underlined (0: on the line below).
    pub across: f32,
    /// The values' sheet font (none: the headings').
    pub value_font: Option<String>,
    pub lines: Vec<Fact>,
}

impl Facts {
    /// Parses `facts: {title, top, first, step, indent, lines: [{title, value, text, when}]}`.
    pub fn parse(g: Get) -> Result<Facts, String> {
        let word = |g: &Get, key: &str| g.str(key).map(str::to_string);
        let mut lines = Vec::new();
        for n in g.node("lines").and_then(|n| n.as_seq()).unwrap_or(&[]) {
            let l = Get(n);
            let when = word(&l, "when");
            if let Some(w) = when.as_deref().filter(|w| !["craft", "item"].contains(w)) {
                return Err(format!("facts: when: '{w}' is not craft or item"));
            }
            let title = word(&l, "title").unwrap_or_default();
            lines.push(Fact {
                title,
                value: word(&l, "value"),
                text: word(&l, "text"),
                zero: word(&l, "zero"),
                when,
                step: l.num("step"),
            });
        }
        if lines.is_empty() {
            return Err("facts: needs lines".into());
        }
        let step = g.num("step").unwrap_or(13.0).max(4.0);
        Ok(Facts {
            title: word(&g, "title"),
            top: g.num("top").unwrap_or(step),
            first: g.num("first").unwrap_or(step * 2.0),
            step,
            indent: g.num("indent").unwrap_or(0.0),
            across: g.num("across").unwrap_or(0.0),
            value_font: word(&g, "value_font"),
            lines,
        })
    }
}

/// `stats:` of a widget: the chosen pilot's stats as rows of ticks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatBars {
    /// `(stat, heading)` in order; the stat `health` is the pilot's health.
    pub rows: Vec<(String, String)>,
    /// From one row to the next.
    pub step: f32,
    /// How many ticks a full bar has, and from one to the next.
    pub ticks: u32,
    pub pitch: f32,
    /// The tick's picture, and the one `health` uses (none: drawn plain).
    pub image: Option<String>,
    pub health_image: Option<String>,
}

impl StatBars {
    /// Parses `stats: {rows: {flying: Flying Ability}, step, ticks, pitch, image, health_image}`.
    pub fn parse(g: Get) -> Result<StatBars, String> {
        let rows: Vec<_> =
            g.map("rows").iter().filter_map(|(k, n)| Some((k.clone(), n.as_str()?.to_string()))).collect();
        if rows.is_empty() {
            return Err("stats: needs rows".into());
        }
        Ok(StatBars {
            rows,
            step: g.num("step").unwrap_or(20.0).max(4.0),
            ticks: g.num("ticks").unwrap_or(30.0).clamp(1.0, 200.0) as u32,
            pitch: g.num("pitch").unwrap_or(6.0).max(1.0),
            image: g.str("image").map(str::to_string),
            health_image: g.str("health_image").map(str::to_string),
        })
    }

    /// The ticks lit for `value` of `full`: none only for nothing at all.
    pub fn lit(&self, value: f32, full: f32) -> u32 {
        if value <= 0.0 || full <= 0.0 {
            return 0;
        }
        ((value / full * self.ticks as f32).round() as u32).clamp(1, self.ticks)
    }
}

/// The keys of `facts:`.
pub fn facts_schema() -> Vec<Field> {
    vec![
        f("title", Ty::Text, "over the headings: text, @key or {value name}"),
        f("top", Ty::Num, "from the box's top to the middle of the title (step)"),
        f("first", Ty::Num, "from the box's top to the middle of the first heading (2 x step)"),
        f("step", Ty::Num, "from one line to the next (13)"),
        f("indent", Ty::Num, "values this far in from their headings (0)"),
        f("across", Ty::Num, "values this far right of their headings, on the same line (0: on the line below)"),
        f("value_font", Ty::Name, "the values' font (default: the headings')"),
        f(
            "lines",
            Ty::List(Box::new(Ty::Struct(vec![
                f("title", Ty::Text, "the heading, text or @key"),
                f("value", Ty::Name, "the live value under it, as a value widget's"),
                f("text", Ty::Text, "the words round it (%s or %d), or a fixed text"),
                f("zero", Ty::Text, "said instead of a value of 0"),
                f("when", Ty::Enum(&["craft", "item"]), "only while one is chosen in the list"),
                f("step", Ty::Num, "from this line to the next (default: the box's step)"),
            ]))),
            "headings with what stands under them",
        ),
    ]
}

/// The keys of `stats:`.
pub fn stats_schema() -> Vec<Field> {
    vec![
        f("rows", Ty::Dict(Box::new(Ty::Text)), "stat (or health): its heading, text or @key"),
        f("step", Ty::Num, "from one row to the next (20)"),
        f("ticks", Ty::Num, "ticks in a full bar (30)"),
        f("pitch", Ty::Num, "from one tick to the next (6)"),
        f("image", Ty::Asset, "a tick (default: drawn plain)"),
        f("health_image", Ty::Asset, "a tick of the health row (default: image)"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn facts_parse_with_their_spacing() {
        let doc =
            yaml::parse("{title: Order, step: 11, lines: [{title: Size, value: item_size, when: item}]}").unwrap();
        let b = Facts::parse(Get(&doc)).unwrap();
        assert_eq!((b.top, b.first, b.step), (11.0, 22.0, 11.0));
        assert_eq!(b.lines[0].value.as_deref(), Some("item_size"));
        // A value may stand alone on its line.
        let alone = yaml::parse("{lines: [{value: x}]}").unwrap();
        assert!(Facts::parse(Get(&alone)).is_ok());
        for bad in ["{lines: []}", "{lines: [{title: x, when: never}]}"] {
            assert!(Facts::parse(Get(&yaml::parse(bad).unwrap())).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_bar_lights_ticks_by_the_share() {
        let doc = yaml::parse("{rows: {flying: Flying}, ticks: 30}").unwrap();
        let b = StatBars::parse(Get(&doc)).unwrap();
        assert_eq!([b.lit(0.0, 100.0), b.lit(1.0, 100.0), b.lit(78.0, 100.0), b.lit(150.0, 100.0)], [0, 1, 23, 30]);
        assert_eq!(b.lit(5.0, 0.0), 0);
        assert!(StatBars::parse(Get(&yaml::parse("{step: 3}").unwrap())).is_err());
    }
}
