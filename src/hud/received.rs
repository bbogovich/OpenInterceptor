//! # Messages received on the radio
//!
//! What somebody says to the player must not be missed in the heat of a battle, so a
//! received message is treated quite differently from a notice of the craft's own
//! instruments ("MISSILE LOCK"), which [`super::MessageLog`] shows for a moment:
//!
//! * its **words** stay for a fixed time (`flight.messages.text`), each message in a row of
//!   its own. With all rows taken it *waits* for one, so every message has its full time; at
//!   most `backlog` wait, or the display would run minutes behind the battle;
//! * the speaker's **picture** shows on the MFD for `picture` seconds, one speaker after another;
//! * a **burst of static** is due, one for messages that come together;
//! * it goes into the **list** of the battle's messages, which the player can open
//!   ([`LogBox`]).
//!
//! Everything here is plain logic on times that the caller gives, without drawing, sound or
//! clocks, so it is unit-tested. `hud::draw` paints it and `app::flight` feeds it.

use crate::content::rules::MessageRules;
use std::collections::VecDeque;
use std::rc::Rc;

/// One received message.
#[derive(Debug, Clone, PartialEq)]
pub struct Received {
    /// Battle time it came, seconds.
    pub at: f64,
    pub text: String,
    /// The voice set of who said it (index into `Ruleset::voices`), if known.
    pub speaker: Option<usize>,
}

/// A picture on the MFD: whose, and from when until when (battle time).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    pub speaker: Option<usize>,
    pub from: f64,
    pub until: f64,
}

/// A picture that waits for the one before it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct NextPicture {
    speaker: Option<usize>,
    /// How long it shows once it is its turn.
    seconds: f64,
    /// Battle time a voice clip ends that it must outlast (0: none).
    clip_end: f64,
    /// No use after this: the words it points at are gone by then.
    before: f64,
}

/// Everything received in this battle, and what of it shows.
///
/// `Rc` ("reference counted") lets a row, the queue and the list share one message instead of
/// each holding a copy of its text.
#[derive(Debug, Default)]
pub struct Inbox {
    /// The messages of this battle, oldest first (the last [`KEPT`] of them).
    log: VecDeque<Rc<Received>>,
    /// The rows of the display: a message and since when it shows.
    rows: Vec<Option<(Rc<Received>, f64)>>,
    waiting: VecDeque<Rc<Received>>,
    picture: Option<Picture>,
    /// Until this battle time the picture stays, even if another speaker waits.
    holds: f64,
    next: VecDeque<NextPicture>,
    /// When the last message came, for the burst of static.
    last: Option<f64>,
}

/// Seconds the picture stays after a voice clip has ended, so that it does not vanish on the
/// last syllable.
const TAIL: f64 = 0.6;
/// The longest a voice clip may hold the picture, seconds.
const LONGEST_CLIP: f32 = 30.0;
/// How many messages are kept: more than any battle has, and a limit all the same.
const KEPT: usize = 500;

impl Inbox {
    /// A message has come at battle time `now`. Returns whether a burst of static is due.
    pub fn receive(&mut self, rules: &MessageRules, now: f64, text: String, speaker: Option<usize>) -> bool {
        let message = Rc::new(Received { at: now, text, speaker });
        self.log.push_back(message.clone());
        while self.log.len() > KEPT {
            self.log.pop_front();
        }
        self.waiting.push_back(message);
        self.update(rules, now);
        // Too many wait: the oldest of them has the least to say about what happens now.
        while self.waiting.len() > rules.backlog {
            self.waiting.pop_front();
        }
        let burst = self.last.is_none_or(|t| now - t >= f64::from(rules.burst_gap));
        self.last = Some(now);
        burst
    }

    /// A voice clip of `length` seconds has begun: the speaker's picture stays until it ends.
    pub fn speak(&mut self, rules: &MessageRules, now: f64, speaker: Option<usize>, length: Option<f32>) {
        let clip = length.map_or(0.0, |l| f64::from(l.clamp(0.0, LONGEST_CLIP)) + TAIL);
        match &mut self.picture {
            Some(p) if p.speaker == speaker && now < p.until => {
                p.until = p.until.max(now + clip);
                self.holds = self.holds.max(now + clip);
            }
            _ => {
                let seconds = f64::from(rules.picture);
                let clip_end = now + clip;
                self.show_next(NextPicture { speaker, seconds, clip_end, before: clip_end.max(now + seconds) });
                self.turn_picture(rules, now);
            }
        }
    }

    /// Moves everything on to battle time `now`. Call it once a tick.
    pub fn update(&mut self, rules: &MessageRules, now: f64) {
        self.rows.resize(rules.rows, None);
        let text = f64::from(rules.text);
        let hurried = rules.text_waiting.map_or(text, |t| f64::from(t).min(text));
        for k in 0..self.rows.len() {
            // With others waiting for the place the words stay a little less long.
            let time = if self.waiting.is_empty() { text } else { hurried };
            if self.rows[k].as_ref().is_some_and(|(_, since)| now - since >= time) {
                self.rows[k] = None;
            }
            if self.rows[k].is_none() {
                if let Some(m) = self.waiting.pop_front() {
                    let seconds = f64::from(rules.picture);
                    self.show_next(NextPicture { speaker: m.speaker, seconds, clip_end: 0.0, before: now + text });
                    self.rows[k] = Some((m, now));
                }
            }
        }
        self.turn_picture(rules, now);
    }

    /// Lines up a picture; one of the same speaker that already waits serves for both.
    fn show_next(&mut self, p: NextPicture) {
        match self.next.back_mut().filter(|n| n.speaker == p.speaker) {
            Some(n) => (n.clip_end, n.before) = (n.clip_end.max(p.clip_end), n.before.max(p.before)),
            None => self.next.push_back(p),
        }
    }

    /// Takes away a picture whose time is over and puts up the next.
    fn turn_picture(&mut self, rules: &MessageRules, now: f64) {
        while let Some(n) = self.next.front().copied() {
            let until = (now + n.seconds).max(n.clip_end);
            match &mut self.picture {
                // The same speaker goes on talking: the picture just stays longer.
                Some(p) if now < p.until && p.speaker == n.speaker => p.until = p.until.max(until),
                Some(p) if now < p.until && (rules.turn.is_none() || now < self.holds) => return,
                _ if now >= n.before || n.seconds <= 0.0 => {}
                _ => {
                    self.picture = Some(Picture { speaker: n.speaker, from: now, until });
                    self.holds = (now + f64::from(rules.turn.unwrap_or(0.0))).max(n.clip_end);
                }
            }
            self.next.pop_front();
        }
        self.picture = self.picture.filter(|p| now < p.until);
    }

    /// The picture for the MFD, if one shows; without it the MFD has its page back.
    pub fn picture(&self) -> Option<Picture> {
        self.picture
    }

    /// The words in row `k` (from 0), and since when they show.
    pub fn row(&self, k: usize) -> Option<(&str, f64)> {
        self.rows.get(k)?.as_ref().map(|(m, since)| (m.text.as_str(), *since))
    }

    /// Who said what is in row `k` (a voice set), if known.
    pub fn row_speaker(&self, k: usize) -> Option<usize> {
        self.rows.get(k)?.as_ref()?.0.speaker
    }

    /// Whether any message shows.
    pub fn showing(&self) -> bool {
        self.rows.iter().any(Option::is_some)
    }

    /// The first row without a message: there a notice of the instruments may show.
    pub fn free_row(&self, rules: &MessageRules) -> Option<usize> {
        (0..rules.rows).find(|k| self.row(*k).is_none())
    }

    /// Shows the last message once more (the player asked for it); one still to be seen, or
    /// none at all, changes nothing. It is not received again: no picture, static or entry.
    pub fn repeat(&mut self, rules: &MessageRules, now: f64) {
        let Some(m) = self.log.back() else { return };
        let there = |x: &Rc<Received>| Rc::ptr_eq(x, m);
        if self.waiting.iter().any(there) || self.rows.iter().flatten().any(|(x, _)| there(x)) {
            return;
        }
        if let Some(k) = self.free_row(rules) {
            self.rows[k] = Some((m.clone(), now));
        }
    }

    /// How many pages of `rows` messages there are: at least one.
    pub fn pages(&self, rows: usize) -> usize {
        self.log.len().div_ceil(rows.max(1)).max(1)
    }

    /// The messages received in this battle, newest first.
    pub fn log(&self) -> impl Iterator<Item = &Received> {
        self.log.iter().rev().map(Rc::as_ref)
    }
}

/// The list of received messages: open or not. Its time is the wall clock's, not the
/// battle's: it closes by itself even while the battle is paused.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct LogBox {
    opened: Option<f64>,
    /// Which page shows, from 0: the newest messages.
    page: usize,
}

impl LogBox {
    /// The key: opens the list; then, while there are older ones (`pages`), turns to them; then
    /// closes it.
    pub fn toggle(&mut self, clock: f64, time: f32, pages: usize) {
        let next = if self.since(clock, time).is_some() { self.page + 1 } else { 0 };
        (self.opened, self.page) = if next == 0 || next < pages { (Some(clock), next) } else { (None, 0) };
    }

    pub fn page(&self) -> usize {
        self.page
    }

    /// Seconds since it was opened; `None` when it is closed or its `time` is over.
    pub fn since(&self, clock: f64, time: f32) -> Option<f32> {
        self.opened.map(|t| (clock - t) as f32).filter(|s| *s < time)
    }
}

/// Elapsed battle time for the list: `03:41`, or `1:02:03` from an hour on.
pub fn elapsed(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    match s / 3600 {
        0 => format!("{:02}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

/// How far a line that is `excess` pixels too wide has moved to the left, `since` seconds
/// after it appeared. It rests for `pause` seconds, moves to its end at `speed` pixels a
/// second, rests there, and begins again. If that would not show its end `within` the time it
/// can be seen, it moves faster.
pub fn scrolled(excess: f32, since: f32, speed: f32, pause: f32, within: f32) -> f32 {
    if excess <= 0.0 {
        return 0.0;
    }
    let travel = (excess / speed.max(1.0)).min((within - 2.0 * pause).max(0.5));
    // `rem_euclid` is the remainder that is never negative.
    let t = since.rem_euclid(travel + 2.0 * pause);
    excess * ((t - pause) / travel).clamp(0.0, 1.0)
}

/// How strong the static over a speaker's picture is (0..1), `since` seconds after it came up
/// and `left` before it goes: nothing but static at first, then a little, and more at the end.
pub fn static_level(since: f32, left: f32) -> f32 {
    let start = 1.0 - since / 0.7;
    let end = 1.0 - left / 0.3;
    start.max(end).clamp(0.22, 1.0)
}

/// The signal graphic's bar heights (0..1) at time `t`: a pulse moving across the bars, so it
/// reads as speech without any art. An array, so that drawing it allocates nothing.
pub fn signal_bars<const N: usize>(t: f32) -> [f32; N] {
    std::array::from_fn(|i| {
        let x = i as f32 * 0.9 + t * 9.0;
        (0.25 + 0.75 * (0.5 + 0.5 * x.sin()) * (0.6 + 0.4 * (x * 0.37 + 1.3).sin().abs())).clamp(0.05, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> MessageRules {
        MessageRules::default()
    }

    /// Steps the inbox at 10 Hz from `from` to `to`.
    fn run(b: &mut Inbox, r: &MessageRules, from: f64, to: f64) {
        for k in 0..=((to - from) * 10.0).round() as i32 {
            b.update(r, from + f64::from(k) / 10.0);
        }
    }

    fn texts(b: &Inbox) -> Vec<Option<&str>> {
        (0..2).map(|k| b.row(k).map(|r| r.0)).collect()
    }

    #[test]
    fn the_words_stay_ten_seconds_and_the_picture_five() {
        let (r, mut b) = (rules(), Inbox::default());
        assert!(b.receive(&r, 100.0, "Help!".into(), Some(3)));
        assert_eq!(b.picture(), Some(Picture { speaker: Some(3), from: 100.0, until: 105.0 }));
        run(&mut b, &r, 100.0, 104.9);
        assert!(b.picture().is_some());
        run(&mut b, &r, 105.0, 109.9);
        assert_eq!(b.picture(), None, "the MFD has its page back");
        assert_eq!(texts(&b), [Some("Help!"), None]);
        run(&mut b, &r, 110.0, 110.0);
        assert!(!b.showing());
    }

    #[test]
    fn messages_take_a_row_each_and_then_wait_for_one() {
        let (r, mut b) = (rules(), Inbox::default());
        assert!(b.receive(&r, 0.0, "a".into(), Some(0)));
        assert!(!b.receive(&r, 1.0, "b".into(), Some(0)), "one burst for messages that come together");
        assert!(b.receive(&r, 4.0, "c".into(), Some(0)));
        assert_eq!(texts(&b), [Some("a"), Some("b")], "nothing shown is replaced");
        assert_eq!(b.free_row(&r), None);
        run(&mut b, &r, 4.0, 10.0);
        assert_eq!(texts(&b), [Some("c"), Some("b")], "b stays where it is");
        run(&mut b, &r, 10.0, 11.0);
        assert_eq!((texts(&b), b.free_row(&r)), (vec![Some("c"), None], Some(1)));
        run(&mut b, &r, 11.0, 19.9);
        assert_eq!(b.row(0), Some(("c", 10.0)), "its full ten seconds, counted from when it showed");
        run(&mut b, &r, 20.0, 20.0);
        assert!(!b.showing());
    }

    #[test]
    fn one_at_a_time_and_sooner_while_another_waits() {
        let r = MessageRules { rows: 1, text_waiting: Some(6.0), ..rules() };
        let mut b = Inbox::default();
        b.receive(&r, 0.0, "a".into(), Some(0));
        b.receive(&r, 1.0, "b".into(), Some(1));
        run(&mut b, &r, 1.0, 5.9);
        assert_eq!(b.row(0), Some(("a", 0.0)));
        run(&mut b, &r, 6.0, 15.9);
        assert_eq!(b.row(0), Some(("b", 6.0)), "nobody waits: its full ten seconds");
        run(&mut b, &r, 16.0, 16.0);
        assert!(!b.showing());
        // One that comes late takes the place at once.
        b.receive(&r, 20.0, "c".into(), None);
        run(&mut b, &r, 20.0, 28.0);
        b.receive(&r, 28.0, "d".into(), None);
        assert_eq!(b.row(0), Some(("d", 28.0)));
    }

    #[test]
    fn a_flood_does_not_leave_the_display_minutes_behind() {
        let (r, mut b) = (rules(), Inbox::default());
        for k in 0..30 {
            b.receive(&r, 0.0, format!("m{k}"), None);
        }
        assert_eq!(texts(&b), [Some("m0"), Some("m1")]);
        let mut seen = Vec::new();
        for k in 0..600 {
            b.update(&r, f64::from(k) / 10.0);
            seen.extend(
                texts(&b).into_iter().flatten().map(str::to_string).filter(|t| !seen.contains(t)).collect::<Vec<_>>(),
            );
        }
        assert_eq!(seen, ["m0", "m1", "m26", "m27", "m28", "m29"], "the newest four waited");
        run(&mut b, &r, 29.9, 30.0);
        assert!(!b.showing(), "two rows and four waiting: over after 30 s");
        let log: Vec<&str> = b.log().map(|m| m.text.as_str()).collect();
        assert_eq!((log.len(), log[0], log[29]), (30, "m29", "m0"), "newest first, and none is lost");
        assert_eq!((b.pages(10), b.pages(7), Inbox::default().pages(10)), (3, 5, 1));
    }

    #[test]
    fn two_speakers_take_turns_on_the_screen() {
        let (r, mut b) = (rules(), Inbox::default());
        b.receive(&r, 0.0, "a".into(), Some(0));
        b.receive(&r, 0.0, "b".into(), Some(1));
        run(&mut b, &r, 0.0, 4.9);
        assert_eq!(b.picture().unwrap().speaker, Some(0));
        run(&mut b, &r, 5.0, 9.9);
        assert_eq!(b.picture().unwrap().speaker, Some(1));
        run(&mut b, &r, 10.0, 10.0);
        assert_eq!(b.picture(), None);
        // The same speaker again keeps the picture up for five seconds from then.
        b.receive(&r, 20.0, "c".into(), Some(1));
        b.receive(&r, 23.0, "d".into(), Some(1));
        assert_eq!(b.picture(), Some(Picture { speaker: Some(1), from: 20.0, until: 28.0 }));
    }

    #[test]
    fn with_a_turn_the_next_speaker_does_not_wait_for_the_whole_time() {
        let (r, mut b) = (MessageRules { turn: Some(2.0), ..rules() }, Inbox::default());
        b.receive(&r, 0.0, "a".into(), Some(0));
        b.receive(&r, 1.0, "b".into(), Some(1));
        assert_eq!((b.row_speaker(0), b.row_speaker(1)), (Some(0), Some(1)));
        run(&mut b, &r, 1.0, 1.9);
        assert_eq!(b.picture().unwrap().speaker, Some(0));
        run(&mut b, &r, 2.0, 6.9);
        assert_eq!(b.picture().unwrap().speaker, Some(1), "and has its five seconds");
        // Nobody is cut short while a clip of theirs plays.
        b.speak(&r, 7.0, Some(2), Some(4.0));
        b.receive(&r, 7.5, "c".into(), Some(0));
        run(&mut b, &r, 7.5, 11.4);
        assert_eq!(b.picture().unwrap().speaker, Some(2));
        run(&mut b, &r, 11.5, 12.0);
        assert_eq!(b.picture().unwrap().speaker, Some(0));
    }

    #[test]
    fn a_voice_clip_keeps_the_picture_until_it_ends() {
        let (r, mut b) = (rules(), Inbox::default());
        b.receive(&r, 0.0, "a".into(), Some(0));
        b.speak(&r, 0.0, Some(0), Some(2.0));
        assert_eq!(b.picture().unwrap().until, 5.0, "a short clip changes nothing");
        b.speak(&r, 0.0, Some(0), Some(8.0));
        assert!((b.picture().unwrap().until - 8.6).abs() < 1e-6);
        // Without words: a wingman's answer to an order.
        let mut b = Inbox::default();
        b.speak(&r, 0.0, Some(2), Some(1.0));
        assert_eq!(b.picture(), Some(Picture { speaker: Some(2), from: 0.0, until: 5.0 }));
        assert_eq!((b.showing(), b.log().count()), (false, 0));
        b.speak(&r, 1.0, Some(3), Some(900.0));
        run(&mut b, &r, 1.0, 40.0);
        assert_eq!(b.picture(), None, "a runaway clip does not keep the screen");
    }

    #[test]
    fn the_last_message_can_be_shown_again() {
        let (r, mut b) = (rules(), Inbox::default());
        b.repeat(&r, 0.0);
        assert!(!b.showing(), "nothing received yet");
        b.receive(&r, 0.0, "a".into(), None);
        b.repeat(&r, 1.0);
        assert_eq!(texts(&b), [Some("a"), None], "it still shows");
        run(&mut b, &r, 1.0, 12.0);
        b.repeat(&r, 12.0);
        assert_eq!((b.row(0), b.picture()), (Some(("a", 12.0)), None));
        assert_eq!(b.log().count(), 1);
    }

    #[test]
    fn the_list_closes_by_itself_or_by_its_key() {
        let mut l = LogBox::default();
        assert_eq!(l.since(5.0, 10.0), None);
        l.toggle(5.0, 10.0, 1);
        assert_eq!(l.since(8.0, 10.0), Some(3.0));
        assert_eq!(l.since(15.0, 10.0), None, "ten seconds are over");
        l.toggle(16.0, 10.0, 1);
        assert_eq!(l.since(16.0, 10.0), Some(0.0), "the key opens it again at once");
        l.toggle(17.0, 10.0, 1);
        assert_eq!(l.since(17.0, 10.0), None);
        // With more than one page the key goes through them first.
        for (at, page) in [(18.0, 0), (19.0, 1), (20.0, 2)] {
            l.toggle(at, 10.0, 3);
            assert_eq!((l.since(at, 10.0), l.page()), (Some(0.0), page));
        }
        l.toggle(21.0, 10.0, 3);
        assert_eq!(l.since(21.0, 10.0), None);
        l.toggle(22.0, 10.0, 3);
        assert_eq!(l.page(), 0, "from the newest again");
    }

    #[test]
    fn times_read_as_minutes_and_seconds() {
        assert_eq!(elapsed(0.4), "00:00");
        assert_eq!(elapsed(221.9), "03:41");
        assert_eq!(elapsed(3723.0), "1:02:03");
        assert_eq!(elapsed(-1.0), "00:00");
    }

    #[test]
    fn a_long_line_rests_moves_rests_and_begins_again() {
        // 100 pixels too wide at 50 a second: 1 s rest, 2 s way, 1 s rest.
        let at = |t: f32| scrolled(100.0, t, 50.0, 1.0, 10.0);
        assert_eq!([at(0.0), at(1.0), at(2.0), at(3.0), at(3.9), at(4.5)], [0.0, 0.0, 50.0, 100.0, 100.0, 0.0]);
        assert_eq!(scrolled(-5.0, 2.0, 50.0, 1.0, 10.0), 0.0, "it fits");
        assert_eq!(scrolled(5000.0, 9.0, 50.0, 1.0, 10.0), 5000.0, "the end is reached before the list closes");
    }

    #[test]
    fn the_signal_moves() {
        let (a, b) = (signal_bars::<12>(0.0), signal_bars::<12>(0.2));
        assert!(a.iter().all(|h| (0.05..=1.0).contains(h)));
        assert_ne!(a, b, "the bars move");
    }

    #[test]
    fn static_hides_the_picture_at_first_and_flickers_at_the_end() {
        assert_eq!(static_level(0.0, 5.0), 1.0);
        assert_eq!(static_level(2.0, 3.0), 0.22);
        assert_eq!(static_level(5.0, 0.0), 1.0);
    }
}
