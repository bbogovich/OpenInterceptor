//! # Inspections: looking a craft over from close by
//!
//! A mission role with `inspect:` can be looked over by the player: its cargo read, its charts or
//! its message taken off. There are two kinds:
//!
//! - **Under way** (`disabled: no`): the player picks one of several craft, so it has to be the
//!   selected target, held within range for a while.
//! - **Stopped** (`disabled: yes`): the craft lies still and the player comes alongside. Being
//!   near is enough. Which target is selected does not matter, because its escort usually still
//!   shoots, and the player has to be free to aim at them meanwhile.
//!
//! [`MissionRun::inspection_hint`] tells the player on screen what is still to be done. It only
//! reads the state that [`MissionRun::inspect`] leaves, so drawing cannot change the battle.

use super::{MissionRun, RoleRun};
use crate::content::mission::InspectDef;
use crate::sim::{ShipId, World};
use glam::Vec3;

/// The nearest stopped craft of the role that has not been inspected yet, and its distance.
fn nearest_stopped(w: &World, r: &RoleRun, at: Vec3) -> Option<(ShipId, f32)> {
    r.members
        .iter()
        .filter(|m| !r.inspected.contains(m))
        // (`get` gives nothing for a craft that is gone.)
        .filter_map(|m| w.get(*m).filter(|s| s.disabled).map(|s| (*m, s.position.distance(at))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The craft of this role the player is inspecting now, if any.
fn held(w: &World, r: &RoleRun, how: &InspectDef, at: Vec3, target: Option<ShipId>) -> Option<ShipId> {
    let fits = |t: ShipId| {
        r.members.contains(&t)
            && !r.inspected.contains(&t)
            && w.get(t).is_some_and(|s| s.position.distance(at) <= how.range && (s.disabled || !how.disabled))
    };
    if let Some(t) = target.filter(|t| fits(*t)) {
        return Some(t);
    }
    if !how.disabled {
        return None;
    }
    // One that has been begun is finished first, even if another drifts nearer.
    if let Some((t, _)) = r.inspecting.filter(|(t, _)| fits(*t)) {
        return Some(t);
    }
    nearest_stopped(w, r, at).filter(|(_, d)| *d <= how.range).map(|(t, _)| t)
}

impl MissionRun {
    /// One tick of the inspections: a craft held long enough is inspected. Leaving its range
    /// starts the wait again.
    pub(super) fn inspect(&mut self, w: &World, lines: &mut Vec<String>) {
        let me = w.get(self.player).map(|p| (p.position, p.target));
        for (r, def) in self.roles.iter_mut().zip(&self.def.roles) {
            let Some(how) = &def.inspect else { continue };
            let Some(t) = me.and_then(|(at, target)| held(w, r, how, at, target)) else {
                r.inspecting = None;
                continue;
            };
            let since = match r.inspecting {
                Some((ship, since)) if ship == t => since,
                _ => {
                    r.inspecting = Some((t, w.time));
                    w.time
                }
            };
            if w.time - since >= how.time as f64 {
                r.inspecting = None;
                r.inspected.push(t);
                lines.push(how.line.replace("{name}", &w.ships[t.index as usize].name));
            }
        }
    }

    /// What the player still has to do for an inspection, for the middle of the screen: how long
    /// to stay, or how near to come to a craft that has been stopped. Nothing once the mission is
    /// decided.
    pub fn inspection_hint(&self, w: &World) -> Option<String> {
        if self.debrief.is_some() || self.secured {
            return None;
        }
        let at = w.get(self.player)?.position;
        let name = |t: ShipId| w.ships[t.index as usize].name.to_uppercase();
        let roles = || self.roles.iter().zip(&self.def.roles).filter_map(|(r, d)| Some((r, d.inspect.as_ref()?)));
        // Under way: it is this one the player wants to hear about.
        if let Some((t, left)) =
            roles().find_map(|(r, how)| r.inspecting.map(|(t, since)| (t, how.time as f64 - (w.time - since))))
        {
            return Some(format!("{}: STAY CLOSE FOR {:.0} S", name(t), left.max(0.0).ceil()));
        }
        roles().filter(|(_, how)| how.disabled).find_map(|(r, how)| {
            let (t, d) = nearest_stopped(w, r, at)?;
            Some(format!("{} HAS STOPPED: COME WITHIN {:.0} M (NOW {d:.0} M)", name(t), how.range))
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::mission::tests::{mission, run};

    /// Two stopped boats and one that still flies, with an escort the player is aiming at.
    const BOATS: &str = "player: {class: fighter}\nroles:\n  boat: {class: fighter, ai: idle, stays_disabled: true, at: {distance: 900m}, inspect: {range: 400m, time: 2s, disabled: yes, line: \"Taken from {name}\"}}\n  guard: {class: fighter, ai: idle, at: {distance: 3km}}\n\
                         objectives: {win: inspected(boat) == 1, lose: destroyed_all(boat)}\n";

    /// The survey ship's charts (0.22.150): with the escort as the target, or none, a stopped
    /// craft is inspected all the same, and the screen says what is to be done.
    #[test]
    fn a_stopped_craft_is_inspected_whatever_the_target() {
        for aim_at_guard in [true, false] {
            let (mut w, mut m) = mission(BOATS);
            let (boat, guard) = (m.roles[0].members[0], m.roles[1].members[0]);
            w.get_mut(m.player).unwrap().target = aim_at_guard.then_some(guard);
            assert_eq!(m.inspection_hint(&w), None, "it still flies");
            w.get_mut(boat).unwrap().yielded = true;
            run(&mut w, &mut m, 0.5);
            let hint = m.inspection_hint(&w).unwrap();
            assert!(hint.contains("COME WITHIN 400 M"), "{hint}");
            // Near it: the wait runs, and starts again when the player leaves.
            let near = w.get(boat).unwrap().position + glam::Vec3::X * 200.0;
            let far = near * 4.0;
            for (place, seconds) in [(near, 1.0), (far, 0.5), (near, 1.5)] {
                w.get_mut(m.player).unwrap().position = place;
                run(&mut w, &mut m, seconds);
                assert!(m.roles[0].inspected.is_empty() && m.debrief.is_none());
            }
            let hint = m.inspection_hint(&w).unwrap();
            assert!(hint.contains("STAY CLOSE FOR 1 S"), "{hint}");
            let lines = run(&mut w, &mut m, 1.0);
            assert!(lines.iter().any(|l| l.starts_with("Taken from")), "{lines:?}");
            assert_eq!(m.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
            assert_eq!(m.inspection_hint(&w), None, "nothing left to do");
        }
    }

    /// A craft under way still has to be picked: flying past a convoy inspects nobody.
    #[test]
    fn a_craft_under_way_has_to_be_the_target() {
        let (mut w, mut m) = mission(&BOATS.replace("disabled: yes, ", "").replace("900m", "200m"));
        run(&mut w, &mut m, 2.5);
        assert!(m.roles[0].inspected.is_empty() && m.inspection_hint(&w).is_none());
        w.get_mut(m.player).unwrap().target = Some(m.roles[0].members[0]);
        run(&mut w, &mut m, 0.5);
        assert!(m.inspection_hint(&w).unwrap().contains("STAY CLOSE"));
        run(&mut w, &mut m, 2.0);
        assert_eq!(m.roles[0].inspected.len(), 1);
    }
}
