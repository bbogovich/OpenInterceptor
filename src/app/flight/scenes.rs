//! # Cutscenes around a battle
//!
//! A mission may name cutscenes (`cutscene: {before: …, win: …}`): one plays ahead of the
//! battle, one when it has ended, ahead of the debriefing. They play *inside* the battle's own
//! screen, which waits underneath, so that nothing else has to know of them: the campaign, a
//! mission from the list and a test flight of the editor all show them, and the battle's report
//! is handed on exactly as without one.
//!
//! [`Curtain`] is the part that decides, without a window: which scene is due, each once, and
//! what was to come next when a scene got in the way.
//!
//! A child module of `flight` (see [`FlightSession`]'s fields there).

use super::FlightSession;
use crate::app::cutscene::CutscenePlayer;
use crate::app::{AppContext, Next};
use crate::content::mission::{MissionDef, BEFORE};

/// Which of a mission's cutscenes have had their turn.
#[derive(Default)]
pub(super) struct Curtain {
    before: bool,
    after: bool,
    /// Where the player was going when the scene began: there they go when it is over.
    then: Option<Next>,
}

impl Curtain {
    /// The cutscene to play now, if any. `result`: how the battle has ended, once that is to be
    /// shown. Each is named once, whether it is watched, skipped or cannot be played.
    fn due(&mut self, def: &MissionDef, result: Option<&str>) -> Option<String> {
        // (`mem::replace` sets the mark and gives back what it was.)
        if !std::mem::replace(&mut self.before, true) {
            if let Some(id) = def.cutscene(BEFORE) {
                return Some(id.to_string());
            }
        }
        let result = result?;
        if std::mem::replace(&mut self.after, true) {
            return None;
        }
        def.cutscene(result).map(str::to_string)
    }

    /// The scene is over: on to where the player was going, or back to the battle's screen.
    fn up(&mut self) -> Next {
        self.then.take().unwrap_or(Next::Stay)
    }
}

impl FlightSession {
    /// Shows the cutscene that plays, or begins the one that is due. `None`: there is none, and
    /// the battle has the screen.
    pub(super) fn cutscene_frame(&mut self, ctx: &mut AppContext) -> Option<Next> {
        if let Some(scene) = &mut self.cutscene {
            if !scene.frame(ctx) {
                // Keep the tablet served, or its taps would all arrive when the scene is over.
                self.console_frame(ctx, &mut Default::default());
                return Some(Next::Stay);
            }
            scene.finish(ctx);
            self.cutscene = None;
            return Some(self.curtain.up());
        }
        let result = self.mission.as_ref().and_then(|m| m.debrief.as_ref()).filter(|_| self.debrief_shown());
        let result = result.map(|d| d.result.clone());
        self.begin_cutscene(ctx, result.as_deref()).then_some(Next::Stay)
    }

    /// `next` is where the battle's screen wants to go. A campaign battle that is left before its
    /// debriefing was up has its closing scene now, and goes there afterwards: its report
    /// is written already, and waits in the context.
    pub(super) fn with_closing_scene(&mut self, ctx: &mut AppContext, next: Next) -> Next {
        if !matches!(next, Next::Strategy) {
            return next;
        }
        let result = ctx.battle_report.as_ref().map(|r| r.result.clone());
        if !self.begin_cutscene(ctx, result.as_deref()) {
            return next;
        }
        self.curtain.then = Some(next);
        Next::Stay
    }

    /// Begins the cutscene that is due, if there is one and it can be played.
    fn begin_cutscene(&mut self, ctx: &mut AppContext, result: Option<&str>) -> bool {
        let Some(id) = self.mission.as_ref().and_then(|m| self.curtain.due(&m.def, result)) else { return false };
        match CutscenePlayer::new(ctx, &id) {
            Ok(c) => self.cutscene = Some(Box::new(c)),
            // Without it the battle goes on as if it had none.
            Err(e) => eprintln!("cutscene {id}: {e}"),
        }
        self.cutscene.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mission(scenes: &[(&str, &str)]) -> MissionDef {
        let cutscene = scenes.iter().map(|(w, id)| (w.to_string(), id.to_string())).collect();
        MissionDef { cutscene, ..Default::default() }
    }

    #[test]
    fn each_scene_plays_once_and_only_for_its_result() {
        let m = mission(&[("before", "opening"), ("win", "triumph"), ("killed", "wake")]);
        for (result, scene) in
            [("win", Some("triumph")), ("killed", Some("wake")), ("lose", None), ("draw", None), ("retreat", None)]
        {
            let mut c = Curtain::default();
            assert_eq!(c.due(&m, None).as_deref(), Some("opening"));
            // The battle: asked every frame, it has nothing to show.
            assert!((0..100).all(|_| c.due(&m, None).is_none()));
            assert_eq!(c.due(&m, Some(result)).as_deref(), scene, "{result}");
            assert!((0..100).all(|_| c.due(&m, Some(result)).is_none()), "{result}: once");
            // Nor for another result that leaving the battle might give it.
            assert!(c.due(&m, Some("win")).is_none());
        }
        // Nothing of the kind without the key.
        let mut c = Curtain::default();
        assert!(c.due(&mission(&[]), None).is_none() && c.due(&mission(&[]), Some("win")).is_none());
    }

    #[test]
    fn the_way_on_is_taken_once() {
        // Left for the campaign: the scene is shown first, then the way leads there, and only once,
        // so that the report is handed in once.
        let mut c = Curtain { then: Some(Next::Strategy), ..Default::default() };
        assert!(matches!(c.up(), Next::Strategy));
        assert!(matches!(c.up(), Next::Stay));
        // Ahead of the battle, or with the debriefing to come, it leads back to the battle's screen.
        assert!(matches!(Curtain::default().up(), Next::Stay));
    }
}
