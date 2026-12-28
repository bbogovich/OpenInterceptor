//! # The list of missions
//!
//! The mod's own missions first, then those of the campaigns it builds on, each with where it
//! comes from; the chosen one's briefing at the right.

use super::{Editor, Prompt, TextBox};
use crate::app::workshop::Drawer;
use crate::content::mission_edit::{Doc, Listed, Origin};

const LIST: [f32; 4] = [40.0, 96.0, 760.0, 512.0];
const FACTS: [f32; 4] = [820.0, 96.0, 420.0, 512.0];

/// Where a mission comes from, in words.
fn from(origin: &Origin) -> &str {
    match origin {
        Origin::Mine => "this mod",
        Origin::Changed => "changed here",
        Origin::Base(pack) => pack,
    }
}

impl Editor {
    /// Draws the page. Returns whether the editor is left.
    pub(super) fn list_page(&mut self, d: &Drawer) -> bool {
        let name = self.library.pack().name.clone();
        d.text(&d.cut(&format!("MISSIONS - {name}"), 900.0, 34.0), 40.0, 62.0, 34.0, "accent");
        let rows: Vec<(String, String, &str)> = self
            .missions
            .iter()
            .map(|m| {
                let colour = if matches!(m.origin, Origin::Base(_)) { "dim" } else { "text" };
                (m.title.clone(), from(&m.origin).to_string(), colour)
            })
            .collect();
        d.group();
        let again = d.list(LIST, &rows, &mut self.list, 0);
        let chosen: Option<Listed> = self.missions.get(self.list.selected).cloned();
        d.panel(FACTS);
        if let Some(m) = &chosen {
            // Kept from frame to frame would be kinder to the processor; one mission's worth
            // of merging is small.
            let mut facts = format!("{}\n\nId: {}\nFrom: {}\n", m.title, m.id, from(&m.origin));
            if let Some(file) = self.library.file_of(&m.id) {
                facts += &format!("File: {file}\n");
            }
            match Doc::open(&self.library, &m.id) {
                Ok(doc) => facts += &format!("\n{}", doc.text(&self.library, &["briefing"]).words),
                Err(e) => facts += &format!("\n{e}"),
            }
            d.paragraph(&facts, FACTS, 17.0);
        } else {
            d.text("No missions.", LIST[0] + 18.0, LIST[1] + 34.0, 19.0, "dim");
        }
        let some = chosen.is_some();
        let own = chosen.as_ref().is_some_and(|m| !matches!(m.origin, Origin::Base(_)));
        let new_only = chosen.as_ref().is_some_and(|m| m.origin == Origin::Mine);
        d.group();
        let hit = d.buttons(&[
            ("Back", true),
            ("Open", some),
            ("New mission", true),
            ("Copy", some),
            ("Rename", new_only),
            ("Remove", own),
        ]);
        if d.input.escape || hit == Some(0) {
            return true;
        }
        let Some(m) = chosen else {
            if hit == Some(2) {
                self.new_mission();
            }
            return false;
        };
        if again || hit == Some(1) || d.input.enter {
            self.open_mission(&m.id);
            return false;
        }
        match hit {
            Some(2) => self.new_mission(),
            Some(3) => match self.library.copy(&m.id) {
                Ok(id) => {
                    self.changed = true;
                    self.message = format!("Copied to {id}");
                    self.refresh(Some(&id));
                }
                Err(e) => self.message = e,
            },
            Some(4) => {
                let mut name = TextBox::new(&m.id);
                name.limit = 40;
                self.prompt = Some(Prompt::Rename { id: m.id, name });
            }
            Some(5) => self.prompt = Some(Prompt::Remove(m)),
            _ => {}
        }
        false
    }

    fn new_mission(&mut self) {
        match self.library.new_mission() {
            Ok(id) => {
                self.changed = true;
                self.message = format!("Made {id}");
                self.refresh(Some(&id));
            }
            Err(e) => self.message = e,
        }
    }
}
