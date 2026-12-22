//! # The picture shown while a battle is set up
//!
//! Loading a battle's models and pictures takes a moment in which nothing is drawn. A
//! campaign can name screens for it (`campaign.loading: {screens, time}`): one of them is
//! shown, moving, for `time`, and stays in the window while the battle loads.

use super::pages::{Facts, Look, Page};
use super::AppContext;
use crate::content::screens::UiAction;
use macroquad::prelude::*;

/// What a loading screen can say: the mission's name.
struct LoadingFacts<'a>(&'a str);

impl Facts for LoadingFacts<'_> {
    fn look(&self, _: &UiAction) -> Look {
        Look::default()
    }
    fn value(&self, name: &str) -> Option<String> {
        (name == "mission").then(|| self.0.to_string())
    }
    fn level(&self, _: &str) -> f32 {
        0.0
    }
}

/// Which of `n` screens is shown when the clock reads `now` seconds: by its hundredths,
/// so that they alternate without a pattern.
fn pick(now: f64, n: usize) -> usize {
    (now * 100.0) as usize % n.max(1)
}

/// Shows one of the campaign's loading screens, if it has any. A key or a click ends the
/// wait. (`async`: the function gives the window a chance to draw at each `next_frame`,
/// and goes on from there in the next one.)
pub async fn show(ctx: &AppContext, mission: &str) {
    let def = &ctx.content.rules.loading;
    let Some(id) = def.screens.get(pick(get_time(), def.screens.len())) else { return };
    let Some(mut page) = Page::find(ctx, Some(id)) else { return };
    let name = ctx.content.rules.missions.iter().find(|m| m.id == mission).map_or("", |m| m.name.as_str());
    let end = get_time() + f64::from(def.time);
    let mut first = true;
    loop {
        page.draw(ctx, &LoadingFacts(name));
        next_frame().await;
        let skipped = get_last_key_pressed().is_some() || is_mouse_button_pressed(MouseButton::Left);
        // (The first frame loads the screen's own pictures; the click that launched the
        // battle may still be new in it.)
        if get_time() >= end || (skipped && !first) {
            return;
        }
        first = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_of_the_screens_is_picked() {
        assert_eq!((pick(1.00, 2), pick(1.01, 2), pick(7.77, 1)), (0, 1, 0));
        assert_eq!(pick(3.0, 0), 0, "none: the caller finds no screen");
        assert_eq!(LoadingFacts("Raid").value("mission").as_deref(), Some("Raid"));
    }
}
