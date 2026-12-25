//! `skins.<id>.dialog.report_boxes`: the boxes that show a report or an important message.
//!
//! An ordinary prompt sizes itself by its text (`app::msgbox`). A **report** is laid out: a
//! title in a band, a sentence in one pane, a list that scrolls in another, buttons on fixed
//! places. A skin writes one such layout for each kind of report or notice:
//!
//! ```yaml
//! dialog:
//!   heading: {font: value}                      # headings and sums in the rows
//!   arrows: {up: [up.png, over.png, on.png], down: [down.png]}
//!   report_boxes:
//!     weekly:
//!       rect: [25, 13, 590, 455]                # the frame, design pixels
//!       frame: 2                                # its frame kit (as styles:)
//!       title: {rect: [81, 60, 474, 33], font: title, fill: [0.4, 0, 0, 0.25]}
//!       list: {rect: [91, 105, 459, 300], step: 13}
//!       buttons: [[115, 435, 204, 14], [321, 435, 204, 14]]
//! ```
//!
//! The names are those of the reports (`weekly`, `monthly`, `module_built`,
//! `research_complete`, `cargo_delivered`) and of the notice kinds (`transmission` ...). A report whose box a
//! skin does not have is shown in [`ReportBox::plain`]; a notice then in the ordinary prompt.

use super::colour;
use crate::content::schema::{f, Get, Ty};

/// A rectangle in the dialog's design space: x, y, width, height.
type Rect = [i32; 4];

/// One pane of a box: where it is, how it is painted and what its words look like.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pane {
    pub rect: Rect,
    /// Painted over the box's own fill; its outline; a shadow to the right and below, pixels.
    pub fill: Option<[f32; 4]>,
    pub line: Option<[f32; 4]>,
    pub shadow: i32,
    /// A sheet font of the skin (default: the dialog's), and a tint for it.
    pub font: Option<String>,
    pub colour: Option<[f32; 4]>,
    /// A list's row pitch (default: the font's line and a third), and how far below the
    /// pane's top the first row's middle is.
    pub step: Option<i32>,
    pub pad: Option<i32>,
    /// How far the words stand above the middle of their row: for a font whose letters hang
    /// below its anchor.
    pub raise: i32,
}

/// What a button does to the clock (`answers`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The clock goes on as it was.
    Keep,
    /// It drops to `clock.on_event`.
    Slow,
}

/// One box.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportBox {
    /// The size of the screen it is laid out on (default: the dialog's `design`).
    pub design: Option<[f32; 2]>,
    /// The frame, and its kit (0-3, as in `styles:`).
    pub rect: Rect,
    pub frame: u8,
    /// How much the screen behind is darkened, 0 to 1.
    pub dim: f32,
    pub title: Option<Pane>,
    pub subtitle: Option<Pane>,
    /// The sentence.
    pub text: Option<Pane>,
    /// The rows, with a column for the scroll arrows at the right.
    pub list: Option<Pane>,
    /// Where a row's two columns start, from the list's left.
    pub columns: [i32; 2],
    /// The colour of the lines between sections, and the scroll column's fill.
    pub rule: [f32; 4],
    pub scroll: [f32; 4],
    /// Capsule buttons, one for each of `answers`.
    pub buttons: Vec<Rect>,
    pub answers: Vec<Answer>,
    /// Text buttons for the notice's links (`clock.notice_links`).
    pub links: Vec<Rect>,
    /// The screen it opens over (`screens.<id>`), turned to the entry it is about.
    pub over: Option<String>,
}

/// The headings' font and tint, and the scroll arrows' images (up, over, pressed).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowLook {
    pub font: Option<String>,
    pub colour: Option<[f32; 4]>,
    pub up: Vec<String>,
    pub down: Vec<String>,
    /// The arrows' size, design pixels (default: the images' own).
    pub size: Option<i32>,
}

impl RowLook {
    /// Reads `heading:` and `arrows:` of a dialog.
    pub(super) fn parse(g: Get) -> Result<RowLook, String> {
        let heading = g.node("heading").map(Get);
        let arrows = g.node("arrows").map(Get);
        Ok(RowLook {
            font: heading.and_then(|h| h.str("font")).map(str::to_string),
            colour: match heading.and_then(|h| h.node("colour")) {
                Some(n) => Some(colour(n).ok_or("heading.colour: expected [r, g, b] or [r, g, b, a]")?),
                None => None,
            },
            size: arrows.and_then(|a| a.num("size")).map(|v| v.max(1.0) as i32),
            up: arrows.map_or_else(Vec::new, |a| a.list("up")),
            down: arrows.map_or_else(Vec::new, |a| a.list("down")),
        })
    }
}

/// `[x, y, w, h]` in whole pixels.
fn rect(n: &[f32]) -> Option<Rect> {
    match n {
        [x, y, w, h] if *w > 0.0 && *h > 0.0 => Some([*x as i32, *y as i32, *w as i32, *h as i32]),
        _ => None,
    }
}

/// A list of rectangles.
fn rects(g: Get, key: &str) -> Result<Vec<Rect>, String> {
    let rows = g.node(key).and_then(|n| n.as_seq()).unwrap_or(&[]);
    rows.iter()
        .map(|r| {
            let v: Vec<f32> =
                r.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.trim().parse().ok()).collect();
            rect(&v).ok_or(format!("{key}: expected [x, y, width, height] rows"))
        })
        .collect()
}

impl Pane {
    fn parse(g: Get) -> Result<Pane, String> {
        let tint = |k: &str| match g.node(k) {
            Some(n) => colour(n).map(Some).ok_or(format!("{k}: expected [r, g, b] or [r, g, b, a]")),
            None => Ok(None),
        };
        Ok(Pane {
            rect: g.nums("rect").and_then(|v| rect(&v)).ok_or("rect: expected [x, y, width, height]")?,
            fill: tint("fill")?,
            line: tint("line")?,
            shadow: g.num("shadow").map_or(0, |v| v.max(0.0) as i32),
            font: g.str("font").map(str::to_string),
            colour: tint("colour")?,
            step: g.num("step").map(|v| v.max(1.0) as i32),
            pad: g.num("pad").map(|v| v as i32),
            raise: g.num("raise").map_or(0, |v| v as i32),
        })
    }

    fn schema() -> Ty {
        let rgba = || Ty::List(Box::new(Ty::Num));
        Ty::Struct(vec![
            f("rect", Ty::Numbers(4), "[x, y, width, height], design pixels"),
            f("fill", rgba(), "painted over the box's fill, RGBA"),
            f("line", rgba(), "its outline"),
            f("shadow", Ty::Num, "a shadow to the right and below, pixels (0)"),
            f("font", Ty::Name, "a sheet font of this skin (default: the dialog's)"),
            f("colour", rgba(), "a tint for the font"),
            f("step", Ty::Num, "list: from row to row, pixels (the font's line and a third)"),
            f("raise", Ty::Num, "the words stand this many pixels above the middle of their row (0)"),
            f("pad", Ty::Num, "list: the first row's middle below the top (half a row and 2)"),
        ])
    }
}

impl ReportBox {
    pub(super) fn parse(g: Get) -> Result<ReportBox, String> {
        let pane = |k: &str| match g.node(k) {
            Some(n) => Pane::parse(Get(n)).map(Some).map_err(|e| format!("{k}.{e}")),
            None => Ok(None),
        };
        let tint = |k: &str, d: [f32; 4]| match g.node(k) {
            Some(n) => colour(n).ok_or(format!("{k}: expected [r, g, b] or [r, g, b, a]")),
            None => Ok(d),
        };
        let buttons = rects(g, "buttons")?;
        let mut answers = Vec::new();
        for a in g.list("answers") {
            answers.push(match a.as_str() {
                "keep" => Answer::Keep,
                "slow" => Answer::Slow,
                o => return Err(format!("answers: '{o}' is not keep or slow")),
            });
        }
        if answers.is_empty() {
            answers = [Answer::Keep, Answer::Slow].into_iter().take(buttons.len()).collect();
        }
        if answers.len() != buttons.len() {
            return Err(format!("answers: {} for {} buttons", answers.len(), buttons.len()));
        }
        let list = pane("list")?;
        let width = list.as_ref().map_or(0, |l| l.rect[2]);
        Ok(ReportBox {
            design: match g.nums("design").as_deref() {
                None => None,
                Some([w, h]) if *w > 0.0 && *h > 0.0 => Some([*w, *h]),
                Some(_) => return Err("design: expected [width, height]".into()),
            },
            rect: g.nums("rect").and_then(|v| rect(&v)).ok_or("rect: expected [x, y, width, height]")?,
            frame: g.num("frame").map_or(1, |v| v.clamp(0.0, 3.0) as u8),
            dim: g.num("dim").unwrap_or(0.55).clamp(0.0, 1.0),
            title: pane("title")?,
            subtitle: pane("subtitle")?,
            text: pane("text")?,
            list,
            columns: match g.nums("columns").as_deref() {
                None => [width / 6, width * 2 / 3],
                Some([a, b]) => [*a as i32, *b as i32],
                Some(_) => return Err("columns: expected [left, right]".into()),
            },
            rule: tint("rule", [0.5, 0.5, 0.5, 0.6])?,
            scroll: tint("scroll", [0.0, 0.0, 0.0, 0.6])?,
            buttons,
            answers,
            links: rects(g, "links")?,
            over: g.str("over").map(str::to_string),
        })
    }

    /// The layout of a report the skin has no box for, in a design space of this size.
    pub fn plain(design: [f32; 2]) -> ReportBox {
        let [w, h] = design.map(|v| v as i32);
        let (l, t, bw, bh) = (w / 8, h / 10, w * 3 / 4, h * 4 / 5);
        let pane = |y: i32, h: i32| Pane { rect: [l + 20, y, bw - 40, h], ..Default::default() };
        let half = (bw - 50) / 2;
        ReportBox {
            design: None,
            rect: [l, t, bw, bh],
            frame: 1,
            dim: 0.55,
            title: Some(pane(t + 10, 24)),
            subtitle: Some(pane(t + 36, 14)),
            text: Some(pane(t + 52, 34)),
            list: Some(pane(t + 90, bh - 130)),
            columns: [(bw - 40) / 6, (bw - 40) * 2 / 3],
            rule: [0.5, 0.5, 0.5, 0.6],
            scroll: [0.0, 0.0, 0.0, 0.6],
            buttons: vec![[l + 20, t + bh - 32, half, 20], [l + 30 + half, t + bh - 32, half, 20]],
            answers: vec![Answer::Keep, Answer::Slow],
            links: Vec::new(),
            over: None,
        }
    }

    /// The fonts its panes name.
    pub(super) fn fonts(&self) -> impl Iterator<Item = &String> {
        [&self.title, &self.subtitle, &self.text, &self.list].into_iter().flatten().filter_map(|p| p.font.as_ref())
    }

    /// Its keys.
    pub(super) fn schema() -> Ty {
        let rgba = || Ty::List(Box::new(Ty::Num));
        let rects = || Ty::List(Box::new(Ty::Numbers(4)));
        Ty::Struct(vec![
            f("design", Ty::Numbers(2), "the size of the screen it is laid out on (the dialog's design)"),
            f("rect", Ty::Numbers(4), "the frame, [x, y, width, height] in design pixels"),
            f("frame", Ty::Num, "its frame kit, 0-3 as in styles (1)"),
            f("dim", Ty::Num, "how much the screen behind is darkened, 0-1 (0.55)"),
            f("title", Pane::schema(), "the band of the title"),
            f("subtitle", Pane::schema(), "the line under the title"),
            f("text", Pane::schema(), "the pane of the sentence"),
            f("list", Pane::schema(), "the pane of the rows, which scroll"),
            f("columns", Ty::Numbers(2), "where a row's two columns start, from the list's left"),
            f("rule", rgba(), "the lines between sections"),
            f("scroll", rgba(), "the fill of the column with the arrows"),
            f("buttons", rects(), "the buttons' places"),
            f(
                "answers",
                Ty::List(Box::new(Ty::Enum(&["keep", "slow"]))),
                "what each button does to the clock: keep, slow",
            ),
            f("links", rects(), "places for the notice's links (clock.notice_links), as text buttons"),
            f("over", Ty::Name, "the screen it opens over, turned to the entry it is about"),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    fn parse(t: &str) -> Result<ReportBox, String> {
        ReportBox::parse(Get(&yaml::parse(t).unwrap()))
    }

    #[test]
    fn a_box_is_read_with_its_panes() {
        let b = parse(
            "rect: [10, 20, 300, 200]\nframe: 2\ndim: 0\ntitle: {rect: [20, 30, 280, 20], fill: [1, 0, 0, 0.5], font: big}\n\
             list: {rect: [20, 60, 240, 100], step: 13}\nbuttons: [[20, 180, 80, 14], [110, 180, 80, 14]]\nover: archive",
        )
        .unwrap();
        assert_eq!((b.rect, b.frame, b.dim), ([10, 20, 300, 200], 2, 0.0));
        assert_eq!(b.title.as_ref().unwrap().fill, Some([1.0, 0.0, 0.0, 0.5]));
        assert_eq!((b.columns, b.list.as_ref().unwrap().step), ([40, 160], Some(13)));
        assert_eq!(b.answers, [Answer::Keep, Answer::Slow], "the usual pair");
        assert_eq!((b.fonts().collect::<Vec<_>>(), b.over.as_deref()), (vec![&"big".to_string()], Some("archive")));
    }

    #[test]
    fn mistakes_are_named() {
        assert!(parse("frame: 1").unwrap_err().starts_with("rect"));
        assert!(parse("rect: [0, 0, 9, 9]\ntitle: {rect: [1, 2]}").unwrap_err().starts_with("title.rect"));
        assert!(parse("rect: [0, 0, 9, 9]\nbuttons: [[1, 1, 9, 9]]\nanswers: [stop]").unwrap_err().contains("stop"));
        assert!(parse("rect: [0, 0, 9, 9]\nanswers: [slow]").unwrap_err().contains("0 buttons"));
    }

    #[test]
    fn the_plain_box_fits_its_design_space() {
        for design in [[640.0, 480.0], [640.0, 360.0]] {
            let b = ReportBox::plain(design);
            let [x, y, w, h] = b.rect;
            let inside = |r: &Rect| r[0] >= x && r[1] >= y && r[0] + r[2] <= x + w && r[1] + r[3] <= y + h;
            let list = b.list.as_ref().unwrap();
            assert!(b.buttons.iter().all(inside) && inside(&list.rect) && list.rect[3] > 100, "{b:?}");
            assert!(list.rect[1] + list.rect[3] <= b.buttons[0][1]);
        }
    }
}
