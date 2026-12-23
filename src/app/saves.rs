//! # The save slots
//!
//! A campaign has nine slots the player chooses and one written automatically (on leaving
//! the map, before a battle, and by F5): ten in all, as in the original. This module knows
//! where they are and what a list of them says; the main menu's load page and the strategy
//! screens' save prompt both show that list.
//!
//! The player's slots come first and the automatic save last, so a row's number and its
//! slot's differ: [`slot_of_row`] turns one into the other.

use super::pages::Row;
use super::AppContext;
use crate::campaign::save;

/// Save slots a player can choose (besides slot 0, the automatic save).
pub const SLOTS: usize = 9;

/// Where slot `slot` of a campaign is saved: slot 0 (the automatic save) is
/// `<user data>/saves/<campaign>.yaml`, slot n is `<campaign>-<n>.yaml` beside it.
pub fn slot_path(campaign: &str, slot: usize) -> Option<std::path::PathBuf> {
    let name = if slot == 0 { format!("{campaign}.yaml") } else { format!("{campaign}-{slot}.yaml") };
    crate::cli::user_data_dir().map(|d| d.join("saves").join(name))
}

/// The slot a list's row stands for: slots 1 to 9, then the automatic save.
pub fn slot_of_row(row: usize) -> usize {
    if row >= SLOTS {
        0
    } else {
        row + 1
    }
}

/// The slots of a campaign as a list shows them.
#[derive(Debug, Clone, Default)]
pub struct Slots {
    /// Each row's name and what is in it, in the order of [`slot_of_row`].
    pub rows: Vec<Row>,
    /// Which rows hold a save.
    pub used: Vec<bool>,
}

impl Slots {
    /// Reads what is in the slots of the campaign `id` (when a list opens, not every frame).
    pub fn read(ctx: &AppContext, id: &str) -> Slots {
        let mut slots = Slots::default();
        for row in 0..=SLOTS {
            let slot = slot_of_row(row);
            let text = slot_path(id, slot).and_then(|p| std::fs::read_to_string(p).ok());
            let name = if slot == 0 { "Automatic".to_string() } else { format!("Slot {slot}") };
            slots.used.push(text.is_some());
            slots.rows.push((name, Some(text.map_or("empty".into(), |t| contents(ctx, &t)))));
        }
        slots
    }

    /// Whether slot `slot` holds a save.
    pub fn has(&self, slot: usize) -> bool {
        self.used.iter().enumerate().any(|(row, used)| *used && slot_of_row(row) == slot)
    }

    /// Whether any slot of the player's holds one.
    pub fn any_chosen(&self) -> bool {
        self.used.iter().take(SLOTS).any(|u| *u)
    }
}

/// What a save holds, in one line: the campaign's date, its level and its money.
fn contents(ctx: &AppContext, text: &str) -> String {
    let rules = &ctx.content.rules;
    let (Some(def), Some(head)) = (rules.strategy.as_ref(), save::summary(text)) else {
        return "cannot be read".into();
    };
    let date = def.start.date.plus_days((head.hours / 24.0).max(0.0) as u32);
    let level = rules.difficulty_levels.get(head.difficulty).map(|l| crate::content::label(l));
    let level = level.map(|l| format!("  {l}")).unwrap_or_default();
    let date = super::strategy::date_text(date);
    format!("{date}{level}  ${}", super::strategy::money(head.money))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_rows_the_players_slots_first_and_the_automatic_save_last() {
        let slots: Vec<usize> = (0..=SLOTS).map(slot_of_row).collect();
        assert_eq!(slots, [1, 2, 3, 4, 5, 6, 7, 8, 9, 0]);
    }

    #[test]
    fn a_list_knows_which_slots_are_used() {
        let mut s = Slots { rows: Vec::new(), used: vec![false; 10] };
        assert!(!s.has(0) && !s.any_chosen());
        s.used[9] = true;
        assert!(s.has(0) && !s.any_chosen(), "only the automatic save");
        s.used[2] = true;
        assert!(s.has(3) && !s.has(2) && s.any_chosen());
    }
}
