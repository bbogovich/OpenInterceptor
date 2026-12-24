//! # The radio menu: orders to the wingmen, and taunts
//!
//! The original's radio (manual p. 103): first the recipient, by number or 0 for everyone,
//! then the order by number; and a second list with the taunts. [`RadioMenu`] is the list
//! that is open. It only says what its rows are and what a choice leads to; the flight
//! screen reads the keys (`flight/input.rs`) and draws it (`flight/draw.rs`), so this part
//! needs no window and is tested.

use crate::content::equipment::SystemKind;
use crate::input::Command;
use crate::sim::{ai, ShipId, World};

/// The orders in the original's sequence (its list ends with the tractor order; *Cover me*
/// is only a key there, so it comes last here).
pub const ORDERS: [(&str, Command); 9] = [
    ("Fire at will", Command::WingFireAtWill),
    ("Attack my target", Command::WingAttackMyTarget),
    ("Ignore my target", Command::WingFormation),
    ("Evasive!", Command::WingEvasive),
    ("Retreat!", Command::WingRetreat),
    ("Radio silence", Command::RadioSilence),
    ("Status report", Command::WingStatus),
    ("Tractor my target", Command::WingTractor),
    ("Cover me", Command::WingCover),
];

/// Which list is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Who is meant.
    Recipient,
    /// What they are to do: one wingman, or all (`None`).
    Orders(Option<ShipId>),
    Taunts,
}

/// The open list and its highlighted row (for the gamepad).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioMenu {
    pub page: Page,
    pub row: usize,
}

/// One row: the digit that chooses it, its text, and what it does.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub digit: u8,
    pub label: String,
    pub choice: Choice,
}

/// What choosing a row leads to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choice {
    /// The orders for this wingman, or for all.
    To(Option<ShipId>),
    /// This command, for this wingman or for all; the menu closes.
    Send(Command, Option<ShipId>),
}

impl RadioMenu {
    pub fn open(page: Page) -> Self {
        RadioMenu { page, row: 0 }
    }

    /// The list's heading.
    pub fn title(&self, w: &World) -> String {
        match self.page {
            Page::Recipient => "RADIO: TO WHOM?".into(),
            Page::Orders(None) => "ORDERS: ALL WINGMEN".into(),
            Page::Orders(Some(id)) => format!("ORDERS: {}", w.ships[id.index as usize].name.to_uppercase()),
            Page::Taunts => "TAUNTS".into(),
        }
    }

    /// The rows of the open list. A list with no rows says so in the menu.
    pub fn rows(&self, w: &World, player: ShipId, silence: bool) -> Vec<Row> {
        match self.page {
            Page::Recipient => {
                let wing = ai::wingmen(w, player);
                let mut rows: Vec<Row> = wing
                    .iter()
                    .take(9)
                    .zip(1..)
                    .map(|(id, digit)| Row {
                        digit,
                        label: w.ships[id.index as usize].name.clone(),
                        choice: Choice::To(Some(*id)),
                    })
                    .collect();
                if wing.len() > 1 {
                    rows.push(Row { digit: 0, label: "All".into(), choice: Choice::To(None) });
                }
                rows
            }
            Page::Orders(who) => ORDERS
                .iter()
                .zip(1..)
                .filter(|((_, c), _)| *c != Command::WingTractor || can_tractor(w, player, who))
                .map(|((label, c), digit)| Row {
                    digit,
                    label: if *c == Command::RadioSilence && silence { "End radio silence" } else { label }.into(),
                    choice: Choice::Send(*c, who),
                })
                .collect(),
            Page::Taunts => w
                .rules
                .flight
                .taunts
                .texts
                .iter()
                .enumerate()
                .map(|(k, text)| Row {
                    digit: ((k + 1) % 10) as u8, // the tenth is on 0
                    label: text.clone(),
                    choice: Choice::Send(Command::Taunt(k as u8), None),
                })
                .collect(),
        }
    }
}

/// Whether anyone the order goes to has a working tractor beam.
fn can_tractor(w: &World, player: ShipId, who: Option<ShipId>) -> bool {
    ai::wingmen(w, player)
        .iter()
        .filter(|id| who.is_none_or(|x| x == **id))
        .any(|id| w.ships[id.index as usize].efficiency(SystemKind::Tractor) > 0.0)
}

/// The voice lines that answer an order, best first: the order's own, then `acknowledge`;
/// for a report, the one that fits the speaker's state, then `status`.
pub fn answer_lines(w: &World, speaker: ShipId, cmd: Command) -> Option<[&'static str; 2]> {
    Some(match cmd {
        Command::WingStatus => {
            let level = ai::condition_level(w, speaker);
            [["status_ok", "status_light", "status_heavy", "status_critical"][level], "status"]
        }
        Command::WingFireAtWill => ["fire_at_will", "acknowledge"],
        Command::WingAttackMyTarget => ["attack_my_target", "acknowledge"],
        Command::WingFormation => ["ignore_my_target", "acknowledge"],
        Command::WingEvasive => ["evasive", "acknowledge"],
        Command::WingRetreat => ["retreat", "acknowledge"],
        Command::WingTractor => ["tractor", "acknowledge"],
        Command::WingCover => ["cover_me", "acknowledge"],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::FactionId;
    use crate::sim::{test_support, Pilot};
    use glam::{Quat, Vec3};

    fn world(wing: usize) -> (World, ShipId) {
        let mut w = test_support::world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        for k in 0..wing {
            let at = Vec3::X * 60.0 * (k + 1) as f32;
            let pilot = Pilot::Ai(ai::AiState::new(ai::Behaviour::Wingman, Some(me), at));
            w.spawn(f, FactionId(0), &format!("Wing {}", k + 1), at, Quat::IDENTITY, pilot);
        }
        (w, me)
    }

    #[test]
    fn a_recipient_then_an_order() {
        let (w, me) = world(2);
        let rows = RadioMenu::open(Page::Recipient).rows(&w, me, false);
        let shown: Vec<_> = rows.iter().map(|r| (r.digit, r.label.as_str())).collect();
        assert_eq!(shown, vec![(1, "Wing 1"), (2, "Wing 2"), (0, "All")]);
        let Choice::To(who) = rows[1].choice else { panic!("a recipient leads to the orders") };
        let menu = RadioMenu::open(Page::Orders(who));
        assert_eq!(menu.title(&w), "ORDERS: WING 2");
        let rows = menu.rows(&w, me, true);
        assert_eq!(rows[0].choice, Choice::Send(Command::WingFireAtWill, who));
        assert_eq!(rows[5].label, "End radio silence");
        // One wingman needs no "All", and nobody gives an empty list.
        let (w, me) = world(1);
        assert_eq!(RadioMenu::open(Page::Recipient).rows(&w, me, false).len(), 1);
        let (w, me) = world(0);
        assert!(RadioMenu::open(Page::Recipient).rows(&w, me, false).is_empty());
    }

    #[test]
    fn the_tractor_order_needs_a_tractor_and_keeps_the_digits() {
        let (w, me) = world(1);
        let has = ai::wingmen(&w, me).iter().any(|i| w.get(*i).unwrap().efficiency(SystemKind::Tractor) > 0.0);
        let rows = RadioMenu::open(Page::Orders(None)).rows(&w, me, false);
        assert_eq!(rows.iter().any(|r| r.digit == 8), has);
        assert_eq!(rows.last().map(|r| r.digit), Some(9), "cover me stays on 9");
    }

    #[test]
    fn a_report_fits_the_damage() {
        let (mut w, me) = world(1);
        let id = ai::wingmen(&w, me)[0];
        let first = |w: &World| answer_lines(w, id, Command::WingStatus).unwrap()[0];
        assert_eq!(first(&w), "status_ok");
        w.get_mut(id).unwrap().shield_fore = 0.0;
        assert_eq!(first(&w), "status_light");
        w.get_mut(id).unwrap().hull *= 0.9;
        assert_eq!(first(&w), "status_heavy");
        w.get_mut(id).unwrap().hull *= 0.4;
        assert_eq!(first(&w), "status_critical");
        assert_eq!(answer_lines(&w, id, Command::Pause), None);
    }
}
