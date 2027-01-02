//! What the player notices of a radio message (`flight: {messages: {…}}`): how long its words
//! stay, how long the speaker's picture shows on the MFD, and the list of messages the player
//! can open. All of it is display only; the simulation never reads it.

use super::*;

/// The rules for received messages (see [`crate::hud::received`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MessageRules {
    /// Seconds the speaker's picture shows on the MFD for each message.
    pub picture: f32,
    /// Seconds after which it makes room for another speaker who waits (`None`: not before its
    /// time is over). Otherwise the words of one would show under the face of another.
    pub turn: Option<f32>,
    /// Seconds the words stay; nothing takes them away sooner.
    pub text: f32,
    /// Seconds after which they make room for another message that waits (`None`: not before
    /// their time is over).
    pub text_waiting: Option<f32>,
    /// Messages show on the radio's screen ([`crate::hud::tv`]), one at a time: in a cockpit on
    /// its `comms` instrument, else on a panel here, `[left, top, width, height]` as shares of
    /// the window. `None`: in the rows of the `message` instrument.
    pub tv: Option<[f32; 4]>,
    /// How many messages show at a time, one to a row.
    pub rows: usize,
    /// How many may wait for a row. One more, and the oldest of them is only in the list.
    pub backlog: usize,
    /// Messages closer together than this many seconds share one burst of static.
    pub burst_gap: f32,
    /// The voice set that speaks for the mission when a line names nobody (`speaker:`).
    pub speaker: Option<String>,
    /// That set's index in [`Ruleset::voices`], filled in by the rules.
    pub speaker_set: Option<usize>,
    pub log: LogLook,
}

/// The list of received messages (`flight: {messages: {log: {…}}}`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogLook {
    /// How many messages it holds; its height never changes.
    pub rows: usize,
    /// Seconds until it closes by itself.
    pub time: f32,
    /// Its top left corner and its width, as shares of the window's width, height and width.
    pub place: [f32; 3],
    /// The height of the letters as a share of the window's height.
    pub letters: f32,
    /// How dark its background is: 0 (none) to 1 (nothing shows through).
    pub opacity: f32,
    /// How fast a line that is too long moves, in letter heights a second.
    pub scroll: f32,
    /// Seconds it rests at either end.
    pub pause: f32,
}

impl Default for LogLook {
    fn default() -> Self {
        LogLook {
            rows: 10,
            time: 10.0,
            place: [0.01, 0.12, 0.3],
            letters: 0.021,
            opacity: 0.5,
            scroll: 5.0,
            pause: 1.0,
        }
    }
}

impl Default for MessageRules {
    fn default() -> Self {
        MessageRules {
            picture: 5.0,
            turn: None,
            text: 10.0,
            text_waiting: None,
            tv: None,
            rows: 2,
            backlog: 4,
            burst_gap: 1.5,
            speaker: None,
            speaker_set: None,
            log: LogLook::default(),
        }
    }
}

impl MessageRules {
    /// Reads `flight.messages`; what it leaves out keeps its default.
    pub(super) fn parse(g: Get) -> MessageRules {
        let d = MessageRules::default();
        let count = |g: Get, k: &str, d: usize, most: f32| g.num(k).map_or(d, |v| v.clamp(0.0, most) as usize);
        let tv = g.node("tv").map(Get).map(|t| match t.nums("panel").as_deref() {
            Some(&[x, y, w, h]) => [x.clamp(0.0, 0.9), y.clamp(0.0, 0.9), w.clamp(0.1, 1.0), h.clamp(0.05, 0.5)],
            _ => [0.27, 0.07, 0.46, 0.13],
        });
        MessageRules {
            picture: g.qty("picture", Unit::Time).unwrap_or(d.picture).max(0.0),
            turn: g.qty("turn", Unit::Time).map(|t| t.max(0.5)),
            text: g.qty("text", Unit::Time).unwrap_or(d.text).max(1.0),
            text_waiting: g.qty("text_waiting", Unit::Time).map(|t| t.max(1.0)),
            tv,
            // The screen holds one message.
            rows: if tv.is_some() { 1 } else { count(g, "rows", d.rows, 5.0).max(1) },
            backlog: count(g, "backlog", d.backlog, 20.0),
            burst_gap: g.qty("burst_gap", Unit::Time).unwrap_or(d.burst_gap).max(0.0),
            speaker: g.str("speaker").map(str::to_string),
            speaker_set: None,
            log: g.node("log").map(|n| LogLook::parse(Get(n))).unwrap_or_default(),
        }
    }

    pub(crate) fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        vec![
            f("picture", Ty::Qty(Unit::Time), "how long the speaker's picture shows on the MFD for each message (5s)"),
            f(
                "turn",
                Ty::Qty(Unit::Time),
                "after this long it makes room for another speaker who waits (not before its time is over)",
            ),
            f("text", Ty::Qty(Unit::Time), "how long the words of a message stay; nothing removes them sooner (10s)"),
            f(
                "text_waiting",
                Ty::Qty(Unit::Time),
                "after this long they make room for another message that waits (not before their time is over)",
            ),
            f(
                "tv",
                Ty::Struct(vec![f(
                    "panel",
                    Ty::Numbers(4),
                    "where it is without a cockpit's comms instrument: [left, top, width, height], 0..1 of the window ([0.27, 0.07, 0.46, 0.13])",
                )]),
                "messages show one at a time on a wide screen, with the speaker's picture (none: in the message rows)",
            ),
            f("rows", Ty::Num, "how many messages show at a time, 1 to 5 (2); with tv always 1"),
            f(
                "backlog",
                Ty::Num,
                "how many may wait for a row; one more, and the oldest of them is only in the list (4)",
            ),
            f(
                "burst_gap",
                Ty::Qty(Unit::Time),
                "messages closer together than this share one burst of static, sounds.radio_static (1.5s)",
            ),
            f("speaker", Ty::Name, "the voice set that speaks for the mission when a line names nobody (none)"),
            f("log", Ty::Struct(LogLook::schema()), "the list of received messages (key: message_log)"),
        ]
    }
}

impl LogLook {
    fn parse(g: Get) -> LogLook {
        let d = LogLook::default();
        let share = |k: &str, d: f32| g.qty(k, Unit::Fraction).unwrap_or(d);
        LogLook {
            rows: g.num("rows").map_or(d.rows, |v| v.clamp(1.0, 30.0) as usize),
            time: g.qty("time", Unit::Time).unwrap_or(d.time).max(1.0),
            place: match g.nums("place").as_deref() {
                Some(&[x, y, w]) => [x.clamp(0.0, 0.95), y.clamp(0.0, 0.95), w.clamp(0.05, 1.0)],
                _ => d.place,
            },
            letters: share("letters", d.letters).clamp(0.005, 0.1),
            opacity: share("opacity", d.opacity).clamp(0.0, 1.0),
            scroll: g.num("scroll").unwrap_or(d.scroll).max(0.5),
            pause: g.qty("pause", Unit::Time).unwrap_or(d.pause).max(0.0),
        }
    }

    fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        vec![
            f("rows", Ty::Num, "how many messages it holds, newest first; its height is fixed (10)"),
            f("time", Ty::Qty(Unit::Time), "it closes by itself after this long (10s)"),
            f(
                "place",
                Ty::Numbers(3),
                "[left, top, width], 0..1 of the window's width, height and width ([0.01, 0.12, 0.3])",
            ),
            f("letters", Ty::Qty(Unit::Fraction), "height of its letters, of the window's height (2.1%)"),
            f("opacity", Ty::Qty(Unit::Fraction), "how dark its background is (50%)"),
            f("scroll", Ty::Num, "how fast a line that is too long moves, letter heights a second (5)"),
            f("pause", Ty::Qty(Unit::Time), "how long such a line rests at either end (1s)"),
        ]
    }
}
