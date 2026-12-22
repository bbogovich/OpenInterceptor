//! # Names the player gives, and questions before something is lost
//!
//! Ships, bases and pilots can be renamed, and a ship's fit saved under a name to be put
//! on others of its class (the original's keyboard button and its "stock ship
//! configurations"). The name is typed in a prompt of the skin's look. A second kind of
//! prompt asks before an order that cannot be taken back.

use super::*;

/// What a typed name is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Naming {
    Craft(usize),
    Base(usize),
    Pilot(usize),
    /// Saves this craft's fit under the name.
    Config(usize),
}

/// Adds what was typed to a name, and takes its last letter off for `erase`.
fn edit(text: &mut String, typed: impl Iterator<Item = char>, erase: bool) {
    for ch in typed.filter(|c| !c.is_control()) {
        if text.chars().count() < crate::campaign::NAME_LETTERS {
            text.push(ch);
        }
    }
    if erase {
        text.pop();
    }
}

impl StrategyScreen {
    /// Opens the prompt for a name, with the present one in it.
    pub(super) fn ask_name(&mut self, what: Naming) {
        let c = &self.campaign;
        let now = match what {
            Naming::Craft(k) => c.craft.get(k).map(|k| k.name.clone()),
            Naming::Base(b) => c.bases.get(b).map(|b| b.name.clone()),
            Naming::Pilot(p) => c.pilots.get(p).map(|p| p.name.clone()),
            Naming::Config(_) => Some(format!("Configuration {}", c.configs.len() + 1)),
        };
        if let Some(now) = now {
            // (Letters typed before the prompt opened are not part of the name.)
            while get_char_pressed().is_some() {}
            self.naming = Some((what, now));
        }
    }

    /// Draws the open name prompt or question. `false`: neither is open.
    pub(super) fn name_prompt(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) -> bool {
        if let Some((text, act)) = self.confirm.clone() {
            if let Some(k) = ask(ctx, input, "confirm", "Are you sure?", &text, &["Yes", "No"]) {
                self.confirm = None;
                if k == 0 {
                    self.act(def, act);
                }
            }
            return true;
        }
        let Some((what, mut text)) = self.naming.take() else { return false };
        edit(&mut text, std::iter::from_fn(get_char_pressed), is_key_pressed(KeyCode::Backspace));
        let title = match what {
            Naming::Craft(_) => "Name this ship",
            Naming::Base(_) => "Name this base",
            Naming::Pilot(_) => "Name this pilot",
            Naming::Config(_) => "Save this fit as",
        };
        // A cursor that blinks twice a second.
        let cursor = if get_time().fract() < 0.5 { "_" } else { " " };
        // (The original's boxes do not draw their title, so the text says what is asked.)
        match ask(ctx, input, "name", "Name", &format!("{title}: {text}{cursor}"), &["OK", "Cancel"]) {
            None => self.naming = Some((what, text)),
            Some(0) => {
                let c = &mut self.campaign;
                let done = match what {
                    Naming::Craft(k) => c.rename_craft(k, &text),
                    Naming::Base(b) => c.rename_base(b, &text),
                    Naming::Pilot(p) => c.rename_pilot(p, &text),
                    Naming::Config(k) => c.save_config(k, &text),
                };
                if let Err(e) = done {
                    self.say(e);
                    self.naming = Some((what, text));
                }
            }
            Some(_) => {}
        }
        true
    }

    /// The saved fits for the chosen craft's class, after the two every class has: the best
    /// in store, and none.
    pub(super) fn config_rows(&self, def: &StrategyDef) -> Vec<Row> {
        let Some(k) = self.chosen_craft() else { return vec![Row::new("No craft here".into(), Act::None)] };
        let cells = |name: &str, what: String| vec![name.to_string(), what];
        let mut rows = vec![
            Row::new("Best in store".into(), Act::FitBest(k)).cells(cells("Best in store", "by price".into())),
            Row::new("Empty".into(), Act::ClearFit(k)).cells(cells("Empty", "its class's own fit".into())),
        ];
        let hull = self.campaign.craft[k].hull;
        for (i, cf) in self.campaign.configs.iter().enumerate().filter(|(_, cf)| cf.hull == hull) {
            let names: Vec<&str> = cf.fit.iter().map(|(_, item)| def.items[*item].name.as_str()).collect();
            rows.push(
                Row::new(cf.name.clone(), Act::ApplyConfig(i))
                    .with("Delete", Act::DeleteConfig(i))
                    .cells(cells(&cf.name, names.join(", ")))
                    .detail(format!("{}\n{}", cf.name, names.join("\n"))),
            );
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_typed_and_erased_up_to_its_length() {
        let mut t = "Ace".to_string();
        edit(&mut t, "s\u{8}\r!".chars(), false);
        assert_eq!(t, "Aces!", "control characters are not letters");
        edit(&mut t, std::iter::empty(), true);
        assert_eq!(t, "Aces");
        edit(&mut t, "x".repeat(99).chars(), false);
        assert_eq!(t.chars().count(), crate::campaign::NAME_LETTERS);
    }
}
