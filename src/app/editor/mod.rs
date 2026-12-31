//! # The mission editor
//!
//! Opened from a mod or pack on the *Mods* and *Packs* pages ([`super::workshop`]), and drawn
//! like them with the campaign's skin. Everything it does to files is the business of
//! [`crate::content::mission_edit`]; here are only the pages:
//!
//! - [`list`]: the missions, with New, Copy, Rename and Remove;
//! - [`mission`]: one mission, a list of what can be changed at the left and the chosen one
//!   at the right. What the list holds comes from [`texts`] (briefing and texts) or
//!   [`fields`] (the simple fields and the parts a later version edits);
//! - [`orders`]: the Orders page, what each group and wave is told to do;
//! - [`groups`]: the Groups page, with [`condition`] (the condition builder, for any page
//!   that asks *when*) and [`pick`] (choosing from a list);
//! - [`waves`]: the Waves page;
//! - [`goals`]: the Goals page, how a mission ends and what it brings;
//! - [`campaign`]: the Campaign page, when and how the campaign offers the mission;
//! - [`check`]: the Check page, with [`trial`] (the computer flies the mission);
//! - [`map`]: a mission's first page, the battlefield ([`view`] has its arithmetic, [`draw`]
//!   its pictures);
//! - [`textbox`] does the typing.
//!
//! **Keyboard and mouse.** Buttons and list rows report themselves to the skin's focus
//! ([`super::focus`]), so that arrows, Tab and Enter work them as on the campaign's screens.
//! While something is typed the focus is left alone ([`Editor::typing`]) and the keys are
//! text.

mod campaign;
mod check;
mod condition;
mod draw;
mod fields;
mod goals;
mod groups;
mod list;
mod map;
mod mission;
mod orders;
mod pick;
mod textbox;
mod texts;
mod trial;
mod view;
mod waves;

use super::widgets::{modal_kind, ListView};
use super::workshop::Drawer;
use super::AppContext;
use crate::content::mission_edit::{Library, Listed, Origin};
use crate::content::pack::{PackInfo, PackKind};
use macroquad::prelude::*;
use mission::Open;
use textbox::TextBox;

/// A question in front of the page.
enum Prompt {
    /// Remove this mission?
    Remove(Listed),
    /// Another id for this mission.
    Rename { id: String, name: TextBox },
    /// There are changes that were not saved.
    Leave,
}

/// The editor of one mod or pack.
pub struct Editor {
    library: Library,
    /// The campaign the game would load to check the mod.
    campaign: Option<String>,
    /// The base can only be played with the original's data.
    base_needs_original: bool,
    missions: Vec<Listed>,
    list: ListView,
    /// The mission being edited, if one is.
    open: Option<Box<Open>>,
    /// The content with this mod, for the map: loaded when the first mission is opened, or
    /// why it cannot be.
    ground: Option<Result<Box<map::Ground>, String>>,
    prompt: Option<Prompt>,
    message: String,
    /// Something was written, so the content must be loaded again.
    pub changed: bool,
    /// A test flight asked for on the Check page, for the app to start.
    flight: Option<Box<super::test_flight::Request>>,
}

impl Editor {
    /// Opens `pack`, which builds on `base` (root first).
    pub(super) fn new(ctx: &AppContext, pack: &PackInfo, base: &[PackInfo]) -> Result<Editor, String> {
        let mods = ctx.content.mods_dir.as_ref().ok_or("there is no folder for mods on this computer")?;
        let language = crate::cli::user_data_dir().and_then(|d| crate::settings::Settings::load(&d).language);
        let library = Library::open(mods, pack, base, language.as_deref().unwrap_or("en"))?;
        let campaign = match pack.kind {
            PackKind::Campaign => Some(pack.id.clone()),
            _ => base.last().map(|p| p.id.clone()),
        };
        let mut editor = Editor {
            campaign,
            base_needs_original: pack.requires_original || base.iter().any(|p| p.requires_original),
            missions: library.list(),
            library,
            list: ListView::default(),
            open: None,
            ground: None,
            prompt: None,
            message: String::new(),
            changed: false,
            flight: None,
        };
        editor.message = editor.library.problems.first().cloned().unwrap_or_default();
        Ok(editor)
    }

    /// The test flight asked for, once.
    pub(super) fn take_flight(&mut self) -> Option<Box<super::test_flight::Request>> {
        self.flight.take()
    }

    /// Says something in the line at the foot of the page.
    pub(super) fn say(&mut self, what: String) {
        self.message = what;
    }

    /// Whether the keys are being typed as text.
    pub(super) fn typing(&self) -> bool {
        matches!(self.prompt, Some(Prompt::Rename { .. })) || self.open.as_ref().is_some_and(|o| o.typing())
    }

    /// Whether the arrow keys turn the map's view instead of moving the focus.
    pub(super) fn wants_arrows(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.wants_arrows())
    }

    /// Reads the list again after something was written, and selects `id` in it.
    fn refresh(&mut self, id: Option<&str>) {
        self.missions = self.library.list();
        if let Some(at) = id.and_then(|id| self.missions.iter().position(|m| m.id == id)) {
            self.list = ListView::at(at);
        }
    }

    fn open_mission(&mut self, id: &str) {
        match Open::new(&self.library, id) {
            Ok(open) => {
                self.open = Some(Box::new(open));
                self.message.clear();
            }
            Err(e) => self.message = e,
        }
    }

    /// One frame. Returns whether the editor was left.
    pub(super) fn frame(&mut self, ctx: &AppContext, d: &mut Drawer) -> bool {
        ctx.ui.focus.layer(if self.open.is_some() { "editor-mission" } else { "editor-list" });
        // Under a question the page is drawn but cannot be worked.
        let input = d.input;
        let asked = self.prompt.is_some();
        if asked {
            d.input = Default::default();
        }
        // Letters typed while nothing is being typed into must not wait for a text box.
        if !self.typing() {
            textbox::drain();
        }
        let left = match self.open.is_some() {
            true => {
                if self.ground.is_none() {
                    self.ground = Some(self.load(ctx).map(|c| Box::new(map::Ground::new(c))));
                }
                self.mission_page(ctx, d);
                false
            }
            false => self.list_page(d),
        };
        d.text(&d.cut(&self.message, 1200.0, 16.0), 40.0, 702.0, 16.0, "accent");
        // A question asked in this frame does not take the press or key that asked it.
        d.input = if asked { input } else { Default::default() };
        if !asked {
            textbox::drain();
        }
        self.answer(ctx, d);
        // Over everything the page drew.
        if ctx.ui.focus.showing() && !self.typing() {
            ctx.ui.focus.draw(ctx.ui.colour("text"), ctx.ui.focus_image());
        }
        left
    }

    /// The question in front of the page, and what is done with the answer.
    fn answer(&mut self, ctx: &AppContext, d: &Drawer) {
        let Some(prompt) = self.prompt.take() else { return };
        let ask =
            |title: &str, body: &str, buttons: &[&str]| modal_kind(&ctx.ui, &d.input, "default", title, body, buttons);
        match prompt {
            Prompt::Remove(m) => {
                let body = match m.origin {
                    Origin::Changed => {
                        format!("Remove this mod's changes to '{}'? The base's mission stays.", m.title)
                    }
                    _ => format!("Remove the mission '{}' from this mod? This cannot be undone.", m.title),
                };
                match ask("Remove", &body, &["Remove", "Keep"]) {
                    Some(0) => match self.library.remove(&m.id) {
                        Ok(()) => {
                            self.changed = true;
                            self.message = format!("Removed {}", m.id);
                            self.refresh(None);
                        }
                        Err(e) => self.message = e,
                    },
                    Some(_) => {}
                    None => self.prompt = Some(Prompt::Remove(m)),
                }
            }
            Prompt::Rename { id, mut name } => match rename_box(ctx, d, &id, &mut name) {
                Some(true) => {
                    let to = name.text();
                    match self.library.rename(&id, &to) {
                        Ok(()) => {
                            self.changed = true;
                            self.message = format!("{id} is now {to}");
                            self.refresh(Some(&to));
                        }
                        Err(e) => {
                            self.message = e;
                            self.prompt = Some(Prompt::Rename { id, name });
                        }
                    }
                }
                Some(false) => {}
                None => self.prompt = Some(Prompt::Rename { id, name }),
            },
            Prompt::Leave => {
                match ask("Unsaved changes", "Save the changes to this mission?", &["Save", "Discard", "Stay"]) {
                    Some(0) => {
                        if self.save(ctx) {
                            self.close_mission();
                        }
                    }
                    Some(1) => self.close_mission(),
                    Some(_) => {}
                    None => self.prompt = Some(Prompt::Leave),
                }
            }
        }
    }

    fn close_mission(&mut self) {
        if let Some(open) = self.open.take() {
            self.refresh(Some(&open.doc.id));
        }
    }

    /// Saves the open mission and has the game read the mod. Returns whether it was written.
    fn save(&mut self, ctx: &AppContext) -> bool {
        let Some(open) = self.open.as_mut() else { return false };
        match open.doc.save(&mut self.library) {
            Ok(files) if files.is_empty() => {
                self.message = "Nothing to save".into();
                true
            }
            Ok(files) => {
                self.changed = true;
                let id = open.doc.id.clone();
                self.message = match self.faults(ctx, &id) {
                    Some(fault) => format!("Saved, but the game finds fault: {fault}"),
                    None => format!("Saved: {}", files.join(", ")),
                };
                true
            }
            Err(e) => {
                self.message = e;
                false
            }
        }
    }

    /// Loads the content as the game would with this mod.
    fn load(&self, ctx: &AppContext) -> Result<crate::content::Content, String> {
        crate::content::Content::load(&self.config(ctx)?)
    }

    /// How the game would load the content with this mod.
    fn config(&self, ctx: &AppContext) -> Result<crate::content::ContentConfig, String> {
        let mut disabled =
            crate::cli::user_data_dir().map(|d| crate::settings::Settings::load(&d).disabled_packs).unwrap_or_default();
        disabled.retain(|x| !x.eq_ignore_ascii_case(&self.library.pack().id));
        let config = crate::content::ContentConfig {
            pack_dirs: ctx.content.pack_dirs.clone(),
            mods_dir: ctx.content.mods_dir.clone(),
            original: ctx.content.original.as_ref().map(|o| o.root.clone()),
            no_original: !self.base_needs_original,
            campaign: self.campaign.clone(),
            disabled,
            ..Default::default()
        };
        if self.base_needs_original && config.original.is_none() {
            return Err("this needs the original game's data, which was not found".into());
        }
        Ok(config)
    }

    /// Loads the content with this mod and returns the first thing it says against the
    /// mission. Not tried where the original's data is needed and not there.
    fn faults(&self, ctx: &AppContext, id: &str) -> Option<String> {
        if self.base_needs_original && ctx.content.original.is_none() {
            return None;
        }
        let content = match self.load(ctx) {
            Ok(c) => c,
            Err(e) => return Some(e),
        };
        let named = format!("missions.{id}");
        content.errors.into_iter().find(|e| {
            e.match_indices(&named)
                .any(|(at, _)| !e[at + named.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
    }
}

/// The question for a new id: `Some(true)` to rename, `Some(false)` to leave it.
///
/// It is not a [`modal_kind`] box: those are drawn with the skin's sheet font, which (like
/// the original game's) has no `_`, and ids are full of them.
fn rename_box(ctx: &AppContext, d: &Drawer, id: &str, name: &mut TextBox) -> Option<bool> {
    ctx.ui.focus.layer("editor-rename");
    let act = name.keys(false);
    let dim = Color::new(0.0, 0.0, 0.0, 0.55);
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), dim);
    d.panel([360.0, 220.0, 560.0, 250.0]);
    d.text("Rename", 390.0, 264.0, 24.0, "accent");
    d.text(&d.cut(&format!("A new id for '{id}'"), 500.0, 16.0), 390.0, 302.0, 16.0, "text");
    d.text("Letters a-z, digits, _ and - only.", 390.0, 326.0, 15.0, "dim");
    name.draw(d, [390.0, 342.0, 500.0, 40.0]);
    let yes = d.button([390.0, 406.0, 240.0, 40.0], "Rename", true) || act == textbox::Act::Commit;
    let no = d.button([650.0, 406.0, 240.0, 40.0], "Cancel", true) || act == textbox::Act::Cancel;
    match (yes, no) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    }
}
