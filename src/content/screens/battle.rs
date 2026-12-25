//! # What the briefing and the debriefing screens are laid out by
//!
//! Two small structs read from a screen's widgets. A [`Muster`] (`muster:` of the map with
//! `source: battle`) says where a briefing puts its ships, how fast it writes and where the
//! chosen pilot's box is; a [`Ledger`] (`ledger:` of the list with `source: debriefing`) says
//! where the debriefing's table has its columns and which words it uses. What they show is
//! worked out in `app::strategy::{muster, ledger}`.

use crate::content::schema::{f, Field, Get, Ty};

/// How a group of ships fills its rows (all in the screen's design space).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rows {
    /// The first ship's middle.
    pub from: [f32; 2],
    /// A ship whose middle would be right of this starts a new row.
    pub limit: f32,
    /// Where the following rows start, and how much farther right every second row does.
    pub back: f32,
    pub shift: f32,
    /// From one row to the next, and between two ships of a row.
    pub step: f32,
    pub gap: f32,
}

impl Rows {
    /// Parses `{from: [x, y], limit, back, shift, step, gap}`.
    fn parse(g: Get, what: &str) -> Result<Rows, String> {
        let from = point(&g, "from")?.ok_or(format!("muster: {what}: needs from: [x, y]"))?;
        let limit = g.num("limit").ok_or(format!("muster: {what}: needs a limit"))?;
        Ok(Rows {
            from,
            limit,
            back: g.num("back").unwrap_or(from[0]),
            shift: g.num("shift").unwrap_or(0.0),
            step: g.num("step").unwrap_or(64.0).max(8.0),
            gap: g.num("gap").unwrap_or(8.0).max(0.0),
        })
    }
}

/// The box about the pilot of the chosen ship.
#[derive(Debug, Clone, PartialEq)]
pub struct PilotBox {
    pub rect: [f32; 4],
    /// The first line's place in the box, and from one line to the next.
    pub first: [f32; 2],
    pub step: f32,
    /// The lines (text or `@key`): `{rank}`, `{pilot}`, `{ship}`, `{class}`, `{number}`; the first two `%d` of a line
    /// are the missions flown and the kills.
    pub lines: Vec<String>,
    /// Written over the box (text or `@key`): that the player flies this ship; and the
    /// button there on another one, which gives it to the player.
    pub yours: Option<String>,
    pub take: Option<String>,
}

/// `muster:`: a briefing's battle display.
#[derive(Debug, Clone, PartialEq)]
pub struct Muster {
    /// Our ships, theirs, and what is defended or attacked when it is more than one.
    pub ours: Rows,
    pub theirs: Rows,
    pub wards: Rows,
    /// What is defended or attacked, when it is one thing.
    pub ward: [f32; 2],
    /// Where the mission's name is written (its middle); none: it is not.
    pub title: Option<[f32; 2]>,
    /// The size of a ship without a picture (its model is drawn).
    pub cell: [f32; 2],
    /// Seconds: until anything shows, for a letter, between two captions, for a ship, for a
    /// step of the line and the box, and the rest before everything is written over again.
    pub delay: f32,
    pub letter: f32,
    pub pause: f32,
    pub ship: f32,
    pub draw: f32,
    pub rest: f32,
    /// The colour of the letter just written.
    pub fresh: Option<[f32; 3]>,
    /// What a ship is called, by class, else by faction (default: its class's name).
    pub words: Vec<(String, String)>,
    /// A small picture on ships of a class or a faction, and its corner from their middle.
    pub badges: Vec<(String, String)>,
    pub badge_at: [f32; 2],
    /// The size it is drawn at; none: its own.
    pub badge_size: Option<[f32; 2]>,
    pub pilot: Option<PilotBox>,
}

/// `[x, y]` under `key`.
fn point(g: &Get, key: &str) -> Result<Option<[f32; 2]>, String> {
    match g.nums(key).as_deref() {
        None if g.node(key).is_none() => Ok(None),
        Some([x, y]) => Ok(Some([*x, *y])),
        _ => Err(format!("{key}: expected [x, y]")),
    }
}

/// The texts of the mapping `key`.
fn texts(g: &Get, key: &str) -> Vec<(String, String)> {
    g.map(key).iter().filter_map(|(k, n)| Some((k.clone(), n.as_str()?.to_string()))).collect()
}

impl Muster {
    /// A display without `muster:`: ours in the left third of `rect`, theirs in the right half.
    pub fn plain(rect: [f32; 4]) -> Muster {
        let [x, y, w, h] = rect;
        let row = |a: f32, b: f32, top: f32| Rows {
            from: [x + w * a, y + h * top],
            limit: x + w * b,
            back: x + w * a,
            shift: 0.0,
            step: 64.0,
            gap: 8.0,
        };
        Muster {
            ours: row(0.08, 0.34, 0.45),
            theirs: row(0.64, 0.95, 0.25),
            wards: row(0.42, 0.56, 0.3),
            ward: [x + w * 0.5, y + h * 0.45],
            title: None,
            cell: [44.0, 40.0],
            delay: 0.0,
            letter: 0.033,
            pause: 0.067,
            ship: 0.133,
            draw: 0.033,
            rest: 5.0,
            fresh: None,
            words: Vec::new(),
            badges: Vec::new(),
            badge_at: [8.0, 6.0],
            badge_size: None,
            pilot: None,
        }
    }

    /// Parses `muster:` of a widget with the rectangle `rect`; what is left out is
    /// [`plain`](Self::plain)'s.
    pub fn parse(g: Get, rect: [f32; 4]) -> Result<Muster, String> {
        let base = Muster::plain(rect);
        let rows = |key: &str, or: Rows| match g.node(key) {
            Some(n) => Rows::parse(Get(n), key),
            None => Ok(or),
        };
        let time = |key: &str, or: f32| g.num(key).unwrap_or(or).max(0.0);
        let pilot = match g.node("box").map(Get) {
            None => None,
            Some(b) => {
                let rect = match b.nums("rect").as_deref() {
                    Some([x, y, w, h]) => [*x, *y, *w, *h],
                    _ => return Err("muster: box: needs rect: [x, y, w, h]".into()),
                };
                let step = b.num("step").unwrap_or(11.0).max(4.0);
                Some(PilotBox {
                    rect,
                    first: point(&b, "first")?.unwrap_or([5.0, step * 0.5]),
                    step,
                    lines: b.list("lines"),
                    yours: b.str("yours").map(str::to_string),
                    take: b.str("take").map(str::to_string),
                })
            }
        };
        Ok(Muster {
            ours: rows("ours", base.ours)?,
            theirs: rows("theirs", base.theirs)?,
            wards: rows("wards", base.wards)?,
            ward: point(&g, "ward")?.unwrap_or(base.ward),
            title: point(&g, "title")?,
            cell: point(&g, "cell")?.unwrap_or(base.cell),
            delay: time("delay", base.delay),
            letter: time("letter", base.letter),
            pause: time("pause", base.pause),
            ship: time("ship", base.ship),
            draw: time("draw", base.draw),
            rest: time("rest", base.rest).max(0.5),
            fresh: match g.nums("fresh").as_deref() {
                None => None,
                Some([r, gg, b]) => Some([*r, *gg, *b]),
                Some(_) => return Err("muster: fresh: expected [r, g, b]".into()),
            },
            words: texts(&g, "words"),
            badges: texts(&g, "badges"),
            badge_at: point(&g, "badge_at")?.unwrap_or(base.badge_at),
            badge_size: point(&g, "badge_size")?,
            pilot,
        })
    }

    /// The entry of `list` for a ship: its class's, else its faction's.
    pub fn named<'a>(list: &'a [(String, String)], class: &str, faction: &str) -> Option<&'a str> {
        let of = |id: &str| list.iter().find(|(k, _)| k == id).map(|(_, v)| v.as_str());
        of(class).or(of(faction))
    }
}

/// `ledger:`: the debriefing's table.
#[derive(Debug, Clone, PartialEq)]
pub struct Ledger {
    /// The heading over it: its text and its middle.
    pub title: Option<(String, [f32; 2])>,
    /// The first line's height, from one line to the next, and extra after a group.
    pub top: f32,
    pub step: f32,
    pub gap: f32,
    /// Where the groups' headings, the rows, the counts and the points start.
    pub left: f32,
    pub rows: f32,
    pub count: f32,
    pub points: f32,
    /// Its words (text or `@key`): the result won and lost, the time (`%d` minutes and
    /// seconds; `time_short` with fewer than ten seconds), the score and the rating.
    pub won: String,
    pub lost: String,
    pub time: String,
    pub time_short: String,
    pub score: String,
    pub rating: String,
}

impl Ledger {
    /// Parses `ledger:` of a widget with the rectangle `rect`.
    pub fn parse(g: Get, rect: [f32; 4]) -> Result<Ledger, String> {
        let [x, y, w, _] = rect;
        let word = |key: &str, or: &str| g.str(key).unwrap_or(or).to_string();
        let step = g.num("step").unwrap_or(12.0).max(4.0);
        let title = match (g.str("title"), point(&g, "title_at")?) {
            (Some(t), Some(at)) => Some((t.to_string(), at)),
            (None, None) => None,
            _ => return Err("ledger: title and title_at go together".into()),
        };
        let time = word("time", "Time: %d:%d");
        Ok(Ledger {
            title,
            top: g.num("top").unwrap_or(y + step * 0.5),
            step,
            gap: g.num("gap").unwrap_or(step * 0.75).max(0.0),
            left: g.num("left").unwrap_or(x),
            rows: g.num("rows").unwrap_or(x + 8.0),
            count: g.num("count").unwrap_or(x + w * 0.65),
            points: g.num("points").unwrap_or(x + w * 0.8),
            won: word("won", "Mission accomplished"),
            lost: word("lost", "Mission failed"),
            time_short: g.str("time_short").map_or(time.clone(), str::to_string),
            time,
            score: word("score", "Score:"),
            rating: word("rating", "Rating:"),
        })
    }
}

/// The keys of `muster:`.
pub fn muster_schema() -> Vec<Field> {
    let rows = || {
        Ty::Struct(vec![
            f("from", Ty::Numbers(2), "the first ship's middle"),
            f("limit", Ty::Num, "a ship farther right than this starts a new row"),
            f("back", Ty::Num, "where the next rows start (from's x)"),
            f("shift", Ty::Num, "every second row starts this much farther right (0)"),
            f("step", Ty::Num, "from one row to the next (64)"),
            f("gap", Ty::Num, "between two ships (8)"),
        ])
    };
    vec![
        f("ours", rows(), "the player's side"),
        f("theirs", rows(), "the other side"),
        f("wards", rows(), "what is defended or attacked, when it is several"),
        f("ward", Ty::Numbers(2), "the middle of what is defended or attacked, when it is one"),
        f("title", Ty::Numbers(2), "the middle of the mission's name (none: not written)"),
        f("cell", Ty::Numbers(2), "the size of a ship shown as its model ([44, 40])"),
        f("delay", Ty::Num, "seconds before anything shows (0)"),
        f("letter", Ty::Num, "seconds a letter takes (0.033)"),
        f("pause", Ty::Num, "seconds between two captions (0.067)"),
        f("ship", Ty::Num, "seconds between two ships (0.133)"),
        f("draw", Ty::Num, "seconds a step of the line and the box takes (0.033)"),
        f("rest", Ty::Num, "seconds before everything is written over again (5)"),
        f("fresh", Ty::Numbers(3), "the colour of the letter just written"),
        f("words", Ty::Dict(Box::new(Ty::Text)), "what a ship is called, by class or faction (the class's name)"),
        f("badges", Ty::Dict(Box::new(Ty::Asset)), "a small picture on ships of a class or faction"),
        f("badge_at", Ty::Numbers(2), "the badge's top left corner from the ship's middle ([8, 6])"),
        f("badge_size", Ty::Numbers(2), "the size a badge is drawn at (its own)"),
        f(
            "box",
            Ty::Struct(vec![
                f("rect", Ty::Numbers(4), "x, y, w, h"),
                f("first", Ty::Numbers(2), "the first line's place in it"),
                f("step", Ty::Num, "from one line to the next (11)"),
                f(
                    "lines",
                    Ty::List(Box::new(Ty::Text)),
                    "text or @key: {rank}, {pilot}, {ship} (the craft's name), {class}, {number}; two %d are missions and kills",
                ),
                f("yours", Ty::Text, "text or @key over the box: the player flies this ship"),
                f("take", Ty::Text, "text or @key of the button there on another ship: the player takes it"),
            ]),
            "the box about the chosen ship, joined to it by a line: its pilot, then cards with its equipment",
        ),
    ]
}

/// The keys of `ledger:`.
pub fn ledger_schema() -> Vec<Field> {
    vec![
        f("title", Ty::Text, "the heading over the table, text or @key"),
        f("title_at", Ty::Numbers(2), "its middle"),
        f("top", Ty::Num, "the first line's height"),
        f("step", Ty::Num, "from one line to the next (12)"),
        f("gap", Ty::Num, "extra space after a group (3/4 step)"),
        f("left", Ty::Num, "where the groups' headings start"),
        f("rows", Ty::Num, "where the rows start"),
        f("count", Ty::Num, "where the counts, and the words for score and rating, start"),
        f("points", Ty::Num, "where the points start"),
        f("won", Ty::Text, "the result of a battle won"),
        f("lost", Ty::Text, "and of any other"),
        f("time", Ty::Text, "how long it took: %d minutes, %d seconds"),
        f("time_short", Ty::Text, "the same with fewer than ten seconds, for a leading 0 (time)"),
        f("score", Ty::Text, "before the score"),
        f("rating", Ty::Text, "before the rating"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    const AREA: [f32; 4] = [0.0, 0.0, 500.0, 200.0];

    #[test]
    fn a_muster_keeps_the_plain_layout_where_it_says_nothing() {
        let doc = yaml::parse(
            "{ours: {from: [10, 20], limit: 90, shift: 4}, title: [250, 8], box: {rect: [300, 160, 150, 30], lines: [a]}, words: {orb: Orb}}",
        )
        .unwrap();
        let m = Muster::parse(Get(&doc), AREA).unwrap();
        assert_eq!((m.ours.back, m.ours.shift, m.title), (10.0, 4.0, Some([250.0, 8.0])));
        assert_eq!(m.theirs, Muster::plain(AREA).theirs);
        assert_eq!(m.pilot.unwrap().step, 11.0);
        assert_eq!(Muster::named(&m.words, "orb", "x"), Some("Orb"));
        assert_eq!(Muster::named(&m.words, "x", "y"), None);
    }

    #[test]
    fn a_wrong_muster_or_ledger_says_why() {
        for bad in ["{ours: {from: [1, 2]}}", "{ward: 3}", "{fresh: [1]}", "{box: {lines: [a]}}"] {
            assert!(Muster::parse(Get(&yaml::parse(bad).unwrap()), AREA).is_err(), "{bad}");
        }
        assert!(Ledger::parse(Get(&yaml::parse("{title: x}").unwrap()), AREA).is_err());
        let l = Ledger::parse(Get(&yaml::parse("{time: \"%d m\"}").unwrap()), AREA).unwrap();
        assert_eq!((l.top, l.time_short.as_str()), (6.0, "%d m"));
    }
}
