//! # The save prompt
//!
//! The list of the player's save slots over the strategy screens: drawn with the campaign's
//! own screen (`campaign.save_screen`, whose `info` widget holds the rows, as the menu's load
//! page does), or as a plain panel. A slot in use asks before it is written over. The same
//! list loads a game, with the menu's load page. Both open from the game menu (F10, a
//! button with `action: game_menu`, or Esc on the first strategy screen), which stands in for the *Game* menu of the original's menu bar.

use super::*;
use crate::app::pages::{draw_rows, Facts, Look, Page};
use crate::app::saves::{slot_of_row, Slots, SLOTS};
use crate::content::screens::UiAction;

/// The prompt while it is up.
#[derive(Default)]
pub(super) struct Saving {
    /// A game is to be loaded, not saved.
    loading: bool,
    /// What is in the slots; read when the prompt is first shown.
    slots: Option<Slots>,
    /// The campaign's screen for it.
    page: Option<Page>,
    /// The row chosen, when its slot is in use and the player is asked about it.
    over: Option<usize>,
}

/// The save page has no values of its own: every button can be used.
struct Plain;

impl Facts for Plain {
    fn look(&self, _: &UiAction) -> Look {
        Look { usable: true, on: false }
    }
    fn value(&self, _: &str) -> Option<String> {
        None
    }
    fn level(&self, _: &str) -> f32 {
        0.0
    }
}

impl StrategyScreen {
    /// The choice of a save slot, while the prompt is up.
    pub(super) fn save_prompt(&mut self, ctx: &AppContext, input: &Input) -> Option<Next> {
        // Taken out while it is worked on, and put back unless it is done.
        let mut s = self.saving.take()?;
        let slots = s.slots.get_or_insert_with(|| {
            let id = ctx.content.campaign.clone().unwrap_or_default();
            let rules = &ctx.content.rules;
            let page = if s.loading { &rules.menu.load_screen } else { &rules.save_screen };
            s.page = Page::find(ctx, page.as_deref());
            Slots::read(ctx, &id)
        });
        if let Some(row) = s.over {
            let (name, value) = &slots.rows[row];
            let held = value.clone().unwrap_or_default();
            let (title, text, yes) = if s.loading {
                ("Load game", format!("{name}: {held}. What you did since your last save is lost."), "Load it")
            } else {
                ("Save game", format!("{name} holds a game: {held}. Save over it?"), "Save over it")
            };
            match ask(ctx, input, "default", title, &text, &[yes, "Cancel"]) {
                Some(0) if s.loading => return Some(Next::LoadSlot { slot: slot_of_row(row) }),
                Some(0) => self.write_slot(ctx, slot_of_row(row)),
                Some(_) => {
                    s.over = None;
                    self.saving = Some(s);
                }
                None => self.saving = Some(s),
            }
            return Some(Next::Stay);
        }
        // (The automatic save can be loaded, but not chosen to save in.)
        let count = if s.loading { SLOTS + 1 } else { SLOTS };
        let mut rows = slots.rows[..count].to_vec();
        rows.push(("Cancel".into(), None));
        let (chosen, left) = pick_row(ctx, input, s.page.as_mut(), title_of(s.loading), &rows);
        match chosen {
            _ if left || input.escape => {}
            Some(row) if row >= count => {}
            Some(row) if slots.used[row] => {
                s.over = Some(row);
                self.saving = Some(s);
            }
            // (An empty slot has nothing to load.)
            Some(row) if !s.loading => self.write_slot(ctx, slot_of_row(row)),
            _ => self.saving = Some(s),
        }
        Some(Next::Stay)
    }

    /// The game menu: saving, loading and leaving for the main menu.
    pub(super) fn game_menu_prompt(&mut self, ctx: &AppContext, input: &Input) -> Option<Next> {
        if !self.game_menu {
            return None;
        }
        let buttons = ["Save game", "Load game", "Main menu", "Continue"];
        let chosen =
            ask(ctx, input, "default", "Game", "Going to the main menu saves the game automatically.", &buttons)
                .or(input.escape.then_some(buttons.len() - 1));
        self.game_menu = chosen.is_none();
        match chosen {
            Some(k @ (0 | 1)) => self.saving = Some(Saving { loading: k == 1, ..Default::default() }),
            Some(2) => {
                if let Err(e) = self.save(ctx) {
                    eprintln!("warning: the automatic save failed: {e}");
                }
                return Some(Next::Menu);
            }
            _ => {}
        }
        Some(Next::Stay)
    }

    fn write_slot(&mut self, ctx: &AppContext, slot: usize) {
        match self.save_slot(ctx, slot) {
            Ok(_) => self.say(format!("Saved to slot {slot}")),
            Err(e) => self.say(format!("Save failed: {e}")),
        }
    }
}

fn title_of(loading: bool) -> &'static str {
    if loading {
        "Load game"
    } else {
        "Save game"
    }
}

/// Draws the rows and returns the one clicked, and whether the page's back button was.
fn pick_row(
    ctx: &AppContext,
    input: &Input,
    page: Option<&mut Page>,
    title: &str,
    rows: &[(String, Option<String>)],
) -> (Option<usize>, bool) {
    let ui = &ctx.ui;
    ui.focus.layer("save");
    if let Some(page) = page {
        page.draw(ctx, &Plain);
        let left = input.clicked && page.at(input.mouse) == Some(&UiAction::Back);
        // The row under the pointer is the lit one: the focus brings the pointer with it.
        // (Rows are drawn once more, lit, when the pointer is over one.)
        if let Some((wd, layout)) = page.list() {
            let pitch = wd.list.row_height.unwrap_or(16.0).min(wd.rect[3] / rows.len() as f32);
            let [x, y, w, _] = wd.rect;
            let over = (0..rows.len())
                .find(|&i| widgets::contains(layout.rect([x, y + i as f32 * pitch, w, pitch]), input.mouse));
            if let Some(hits) = draw_rows(ctx, wd, &layout, rows, over.unwrap_or(usize::MAX)) {
                // (The rows first: the focus starts on the first spot reported.)
                hits.iter().chain(page.places().map(|(_, r)| r)).for_each(|r| ui.focus.spot(*r));
                return (over.filter(|_| input.clicked), left);
            }
        }
    }
    let (sw, sh) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
    let (w, line) = ((sw * 0.5).clamp(360.0, 760.0), (sh * 0.055).clamp(26.0, 44.0));
    let h = line * (rows.len() as f32 + 1.6);
    let (x, y) = ((sw - w) * 0.5, (sh - h) * 0.45);
    ui.panel(x, y, w, h);
    ui.text_in(title, x + 24.0, y + line * 0.8, line * 0.6, ui.colour("border"));
    let mut chosen = None;
    for (i, (name, value)) in rows.iter().enumerate() {
        let label = value.as_ref().map_or(name.clone(), |v| format!("{name}: {v}"));
        let r = [x + 24.0, y + line * (i as f32 + 1.2), w - 48.0, line * 0.9];
        if widgets::button(ui, input, r, &label, true) {
            chosen = Some(i);
        }
    }
    (chosen, false)
}
