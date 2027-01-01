//! # Launching a mission, and orders to craft already out
//!
//! An interception or an attack takes the ready craft of the current base. With a launch
//! dialog (`campaign.launch_screen`) the player chooses them first, up to the campaign's
//! limit (`launch.max_craft`); without one they all go, up to the same limit.
//!
//! A squadron on the map can be ordered home or after another contact: its menu offers
//! both, and a new target is the next contact clicked on the map.

use super::*;
use crate::content::rules::Ruleset;

/// The craft of `base` that can fly now — in their hangar, with a ready pilot — at most as
/// many as one mission takes.
pub(super) fn ready(c: &Campaign, def: &StrategyDef, base: usize) -> Vec<usize> {
    let most = if def.max_launch == 0 { usize::MAX } else { def.max_launch };
    (0..c.craft.len()).filter(|&k| c.craft[k].base == base && can_fly(c, k)).take(most).collect()
}

/// [`ready`], and the grapplers that go along.
pub(super) fn ready_all(c: &Campaign, def: &StrategyDef, base: usize) -> Vec<usize> {
    with_tugs(ready(c, def, base), c, def, base)
}

/// Those of [`ready`] that can fight: a transport carries people, not weapons.
fn ready_fighters(c: &Campaign, def: &StrategyDef, base: usize) -> Vec<usize> {
    let most = if def.max_launch == 0 { usize::MAX } else { def.max_launch };
    let fights = |k: &usize| c.craft[*k].base == base && can_fly(c, *k) && !c.is_transport(def, *k);
    (0..c.craft.len()).filter(fights).take(most).collect()
}

/// The grapplers of `base` in their hangar, as many as one mission takes: nobody has to be found
/// to fly them.
fn tugs(c: &Campaign, def: &StrategyDef, base: usize) -> Vec<usize> {
    let here = |k: &usize| c.craft[*k].base == base && tug_ready(c, def, *k);
    (0..c.craft.len()).filter(here).take(def.max_grapplers).collect()
}

fn tug_ready(c: &Campaign, def: &StrategyDef, k: usize) -> bool {
    c.is_grappler(def, k) && c.craft[k].away.is_none() && !c.craft[k].adrift
}

/// `craft` with the base's grapplers behind them, if anybody goes.
fn with_tugs(mut craft: Vec<usize>, c: &Campaign, def: &StrategyDef, base: usize) -> Vec<usize> {
    if !craft.is_empty() {
        craft.extend(tugs(c, def, base));
    }
    craft
}

fn can_fly(c: &Campaign, k: usize) -> bool {
    c.craft[k].away.is_none()
        && !c.craft[k].adrift
        && c.pilots.iter().any(|p| p.craft == Some(k) && p.state == PilotState::Ready)
}

/// Turns `picked` until the next craft that `may` lead stands first, and returns it. The
/// others keep flying in the same order behind it.
fn turn_to_next(picked: &mut [usize], may: impl Fn(usize) -> bool) -> Option<usize> {
    for _ in 0..picked.len() {
        picked.rotate_left(1);
        if may(picked[0]) {
            return Some(picked[0]);
        }
    }
    None
}

/// Takes `k` into `picked` or leaves it out. An error when the mission is full.
fn toggle(picked: &mut Vec<usize>, k: usize, most: usize) -> Result<(), String> {
    if let Some(at) = picked.iter().position(|p| *p == k) {
        picked.remove(at);
    } else if most > 0 && picked.len() >= most {
        return Err(format!("At most {most} craft fly one mission"));
    } else {
        picked.push(k);
    }
    Ok(())
}

impl StrategyScreen {
    /// The orders this module carries out. `false`: another kind of order.
    pub(super) fn launch_act(&mut self, def: &StrategyDef, act: Act) -> bool {
        let done = match act {
            // The dialog first, when the campaign's screens have one and somebody can fly.
            Act::Intercept(_) | Act::Attack(_) | Act::Assignment(_) => {
                let shown = self.history.is_some() && !self.testbed;
                let Some(screen) = self.launch_screen.clone().filter(|_| shown) else {
                    let Act::Assignment(i) = act else { return false };
                    let craft = ready(&self.campaign, def, self.base);
                    self.depart(i, with_tugs(craft, &self.campaign, def, self.base));
                    return true;
                };
                let ready = ready(&self.campaign, def, self.base);
                let none = ready.is_empty();
                let ready = with_tugs(ready, &self.campaign, def, self.base);
                self.picked = if def.launch_empty { Vec::new() } else { ready };
                if none {
                    Err("No ready craft with a pilot at this base".to_string())
                } else {
                    self.launching = Some(act);
                    if let Some(h) = self.history.as_mut() {
                        h.open_dialog(&screen);
                    }
                    Ok(None)
                }
            }
            Act::Pick(k) if tug_ready(&self.campaign, def, k) => self.pick_kind(def, k, true).map(|_| None),
            Act::Pick(k) if self.defending() && self.campaign.is_transport(def, k) => {
                Err("A transport cannot fight".into())
            }
            Act::Pick(k) if can_fly(&self.campaign, k) => self.pick_kind(def, k, false).map(|_| None),
            Act::Pick(_) => Err("It cannot fly now".into()),
            Act::Recall(k, slow) => self.campaign.recall(def, k).map(|_| {
                if slow {
                    self.speed = def.clock.on_event;
                }
                Some("Returning to base")
            }),
            Act::Retarget(k) => {
                self.redirecting = Some(k);
                Ok(Some("Click the new target, or a region to patrol"))
            }
            Act::Patrol(to) => {
                // (Refused, the question stays open: another place may be in reach.)
                let craft = self.targeting.clone().unwrap_or_default();
                self.campaign.patrol(def, &craft, to).map(|_| {
                    self.targeting = None;
                    Some("On patrol")
                })
            }
            Act::PatrolHere(k) => self.campaign.patrol_from_here(def, k, None).map(|_| Some("On patrol")),
            _ => return false,
        };
        match done {
            Ok(Some(said)) => self.say(said),
            Ok(None) => {}
            Err(e) => self.say(e),
        }
        true
    }

    /// Takes craft `k` along or leaves it here. Grapplers and the others each have their own
    /// limit; the grapplers stand last, so that the first is always somebody who can lead.
    fn pick_kind(&mut self, def: &StrategyDef, k: usize, tug: bool) -> Result<(), String> {
        let c = &self.campaign;
        let (mut tugs, mut others): (Vec<usize>, Vec<usize>) =
            self.picked.iter().partition(|&&j| c.is_grappler(def, j));
        let done = match tug {
            true if def.max_grapplers == 0 => Err("No grapplers on this mission".into()),
            true => toggle(&mut tugs, k, def.max_grapplers)
                .map_err(|_| format!("At most {} grapplers go along", def.max_grapplers)),
            false => toggle(&mut others, k, def.max_launch),
        };
        others.extend(tugs);
        self.picked = others;
        done
    }

    /// Whether craft `k` can be the player's on the mission being launched: it carries the
    /// missile the mission needs, if it needs one.
    fn may_lead(&self, def: &StrategyDef, k: usize) -> bool {
        if self.campaign.is_grappler(def, k) {
            return false;
        }
        let Some(missile) = &self.must_carry else { return true };
        self.campaign.loadout(def, k).missiles.iter().any(|(id, rounds)| id == missile && *rounds > 0)
    }

    /// The chosen craft the player will fly.
    fn leader(&self, def: &StrategyDef) -> Option<usize> {
        self.picked.iter().copied().find(|&k| self.may_lead(def, k))
    }

    /// `mission(lead)`: the player takes the next of the chosen craft.
    pub(super) fn next_leader(&mut self, def: &StrategyDef) {
        // (Taken out while it is turned: `may_lead` reads the rest of the screen.)
        let mut picked = std::mem::take(&mut self.picked);
        let before = picked.iter().copied().find(|&k| self.may_lead(def, k));
        let now = turn_to_next(&mut picked, |k| self.may_lead(def, k));
        // (The grapplers behind the others again.)
        let c = &self.campaign;
        picked.sort_by_key(|&k| c.is_grappler(def, k));
        self.picked = picked;
        match now {
            None => self.say("Choose at least one craft"),
            Some(k) if before == now => {
                self.say(format!("Of the craft chosen, only {} can lead", self.campaign.craft[k].name))
            }
            Some(k) => self.say(format!("You fly {}", self.campaign.craft[k].name)),
        }
    }

    /// `mission(launch)`: sends the chosen craft and closes the dialog.
    pub(super) fn launch_mission(&mut self, def: &StrategyDef) {
        if self.picked.iter().all(|&k| self.campaign.is_grappler(def, k)) {
            // (With an empty dialog this is an easy slip: a box says so, not a passing line.)
            match def.launch_empty {
                true => self.waiting.push_back((def.words.none_chosen.clone(), NoticeKind::Other, None)),
                false => self.say(def.words.none_chosen.clone()),
            }
            return;
        }
        let Some(act) = self.launching else { return };
        let craft = std::mem::take(&mut self.picked);
        let sent = match act {
            Act::Assignment(i) => {
                self.cancel_mission();
                self.depart(i, craft);
                return;
            }
            Act::Defend(pending) => {
                self.cancel_mission();
                self.departing = self.defence_mission(def, pending).map(|m| (m, craft, pending));
                return;
            }
            Act::PickTarget => {
                self.cancel_mission();
                self.choose_target(def, craft);
                return;
            }
            Act::Attack(place) => self.campaign.assault(def, place, &craft).map(|_| ()),
            Act::Intercept(id) => self.campaign.intercept(def, id, &craft),
            _ => Ok(()),
        };
        match sent {
            Ok(()) => {
                self.cancel_mission();
                self.say(format!("{} craft launched", craft.len()));
            }
            // The dialog stays, with its craft: leaving one out may be all it takes.
            Err(e) => {
                self.picked = craft;
                self.say(e);
            }
        }
    }

    /// The player flies to the help of something under attack: the launch dialog opens with
    /// the ready craft of the current base, or of the first base that has any. Without a
    /// dialog they all go. `false`: nobody can, or the campaign has no mission for it.
    pub(super) fn defend(&mut self, def: &StrategyDef, pending: PendingBattle) -> bool {
        let Some(mission) = self.defence_mission(def, pending) else { return false };
        let c = &self.campaign;
        let bases = std::iter::once(self.base).chain(0..c.bases.len());
        let found = bases.map(|b| (b, ready_fighters(c, def, b))).find(|(_, craft)| !craft.is_empty());
        let Some((base, craft)) = found else { return false };
        let own_screens = self.history.is_some() && !self.testbed;
        match (self.launch_screen.clone().filter(|_| own_screens), self.history.as_mut()) {
            (Some(screen), Some(h)) => {
                h.open_dialog(&screen);
                self.base = base;
                self.picked = with_tugs(craft, &self.campaign, def, base);
                self.launching = Some(Act::Defend(pending));
            }
            _ => self.departing = Some((mission, with_tugs(craft, &self.campaign, def, base), pending)),
        }
        true
    }

    /// Whether the launch dialog is choosing the craft for a defence.
    pub(super) fn defending(&self) -> bool {
        matches!(self.launching, Some(Act::Defend(_)))
    }

    /// The mission that defends what `pending` names.
    pub(super) fn defence_mission(&self, def: &StrategyDef, pending: PendingBattle) -> Option<String> {
        let l = def.logistics.as_ref();
        match pending {
            PendingBattle::Convoy(_) => l?.ambush_mission.clone(),
            PendingBattle::Survey(_) => l?.survey_mission.clone(),
            PendingBattle::Strike(_) => l?.strikes.as_ref()?.mission.clone(),
            PendingBattle::Colony(k) => self.campaign.colony_mission(def, k),
            PendingBattle::Joint => self.campaign.joint_mission(def),
            PendingBattle::Contact(_) | PendingBattle::Story => None,
        }
    }

    /// Flies a defence with `party`; the player takes the first craft.
    pub(super) fn fly_defence(
        &mut self,
        def: &StrategyDef,
        mission: String,
        party: Vec<usize>,
        pending: PendingBattle,
    ) -> Option<Next> {
        let lead = party.first().copied()?;
        // Answered: not asked again while it is flown.
        (self.convoy, self.survey, self.colony, self.strike) = (None, None, None, None);
        self.party = party;
        Some(self.fly(def, lead, mission, pending))
    }

    /// The waiting mission `i` starts with `craft` on the next frame.
    fn depart(&mut self, i: usize, craft: Vec<usize>) {
        if craft.is_empty() {
            self.say("No ready craft with a pilot at this base");
        } else if let Some(m) = self.campaign.story.assignments.get(i) {
            self.departing = Some((m.clone(), craft, PendingBattle::Story));
        }
    }

    /// Flies a mission of the story with `party`. The player takes the first craft, or the
    /// first that carries what the mission needs; nobody does: it is not flown.
    pub(super) fn fly_story(
        &mut self,
        rules: &Ruleset,
        def: &StrategyDef,
        mission: String,
        party: Vec<usize>,
    ) -> Option<Next> {
        let m = rules.missions.iter().find(|m| m.id == mission);
        let mut lead = party.first().copied()?;
        if let Some((missile, text)) = m.and_then(|m| m.needs.as_ref()) {
            let carries = |k: &usize| {
                self.campaign.loadout(def, *k).missiles.iter().any(|(id, rounds)| id == missile && *rounds > 0)
            };
            let Some(k) = party.iter().copied().find(|k| carries(k)) else {
                // In a box of its own: a line at the foot is too easily missed for this.
                self.notice(text);
                return None;
            };
            lead = k;
        }
        self.party = party;
        self.story_mission = Some(mission.clone());
        let mut next = self.fly(def, lead, mission, PendingBattle::Story);
        // The capital ship the mission is about.
        let c = &self.campaign;
        let flagship = m.and_then(|m| def.base_type(m.flagship.as_deref()?));
        let ship = flagship.and_then(|t| (0..c.bases.len()).find(|&b| c.bases[b].base_type == t));
        if let Next::CampaignBattle { carry, .. } = &mut next {
            carry.attacked = ship.and_then(|b| c.ship_in_battle(def, b));
        }
        Some(next)
    }

    /// Closes the launch dialog. Returns whether it was open.
    pub(super) fn cancel_mission(&mut self) -> bool {
        if self.launching.take().is_none() {
            return false;
        }
        if let Some(h) = self.history.as_mut() {
            h.back();
        }
        true
    }

    /// `--screen` with the launch dialog: as if against the campaign's first raid.
    pub(super) fn preview_launch(&mut self, def: &StrategyDef) {
        let Some(pos) = self.campaign.systems.first().map(|s| s.pos).filter(|_| !def.raids.is_empty()) else { return };
        let id = u32::MAX - 1;
        self.campaign.contacts.push(crate::campaign::Contact {
            id,
            raid: 0,
            pos,
            dest: pos,
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        });
        self.picked = if def.launch_empty { Vec::new() } else { ready(&self.campaign, def, self.base) };
        self.launching = Some(Act::Intercept(id));
    }

    /// The launch dialog's list: the current base's craft with their pilots and state.
    pub(super) fn launch_rows(&self, def: &StrategyDef) -> Vec<Row> {
        let c = &self.campaign;
        let leader = self.leader(def);
        let row = |(k, cr): (usize, &crate::campaign::Craft)| {
            let pilot = c.pilots.iter().find(|p| p.craft == Some(k));
            let tug = c.is_grappler(def, k);
            let state = match (cr.away.is_some(), pilot.map(|p| p.state).or(tug.then_some(PilotState::Ready))) {
                (true, _) => "On a mission".to_string(),
                _ if cr.adrift => "Engine out".into(),
                (_, None) => "No pilot".into(),
                (_, Some(PilotState::Ready)) => match cr.condition {
                    _ if leader == Some(k) => "You fly".into(),
                    // (What is left of the hull, and the days its repair still takes: "33 %, 3 d".)
                    Some(d) if d[0] < 0.995 => {
                        let days = cr.repair_days(def).map_or(String::new(), |n| format!(", {:.0} d", n.ceil()));
                        format!("{:.0} %{days}", d[0] * 100.0)
                    }
                    _ => "Ready".into(),
                },
                (_, Some(_)) => "Pilot unfit".into(),
            };
            let name = match tug {
                true => c.flown_by(def, k, "-"),
                false => pilot.map_or("-".to_string(), |p| p.name.clone()),
            };
            let mut row = Row::new(cr.name.clone(), Act::Pick(k)).cells(vec![cr.name.clone(), name, state]);
            row.marked = Some(self.picked.contains(&k));
            row.about = Some(Act::AssignPilot(k));
            row
        };
        c.craft.iter().enumerate().filter(|(_, cr)| cr.base == self.base).map(row).collect()
    }

    /// The launch dialog's values: what the mission is against, and how many are chosen.
    pub(super) fn launch_value(&self, def: &StrategyDef, name: &str) -> Option<String> {
        let c = &self.campaign;
        Some(match name {
            "target" => match self.launching {
                Some(Act::Intercept(id)) => {
                    let k = c.contacts.iter().find(|k| k.id == id);
                    k.map_or("Contact lost".into(), |k| def.raids[k.raid].name.clone())
                }
                Some(Act::Assignment(i)) => self.assignments.get(i).cloned().unwrap_or_default(),
                Some(Act::Attack(AlienPlace::Base(_))) => "Attack on an enemy base".into(),
                Some(Act::Defend(p)) => {
                    let at = |s: usize| c.systems[s].name.clone();
                    let l = &c.logistics;
                    match p {
                        PendingBattle::Survey(s) => {
                            l.surveys.get(s).map(|x| format!("Defend the survey ship at {}", at(x.system)))
                        }
                        PendingBattle::Strike(f) => {
                            l.facilities.get(f).map(|x| format!("Defend the construction at {}", at(x.system)))
                        }
                        PendingBattle::Colony(k) => {
                            c.colonies.ships.get(k).map(|x| format!("Defend the colony ship {}", x.name))
                        }
                        PendingBattle::Joint => {
                            let names = c.joint_names(def);
                            let name = |key: &str| {
                                names.iter().find(|(k, _)| k == key).map_or("", |(_, n)| n.as_str()).to_string()
                            };
                            Some(format!("Raid on {} of {}", name("target"), name("victim")))
                        }
                        _ => Some("Escort the supply convoy".into()),
                    }
                    .unwrap_or_default()
                }
                Some(Act::PickTarget) => "The target is chosen on the map next".into(),
                Some(Act::Attack(AlienPlace::Outpost(_))) => "Attack on an enemy outpost".into(),
                _ => String::new(),
            },
            "chosen" if def.max_launch > 0 => {
                let tugs = self.picked.iter().filter(|&&k| c.is_grappler(def, k)).count();
                let more = if tugs > 0 { format!(" + {tugs}") } else { String::new() };
                format!("{} of {}{more}", self.picked.len() - tugs, def.max_launch)
            }
            "chosen" => self.picked.len().to_string(),
            "you_fly" => self.leader(def).map_or("-".into(), |k| c.craft[k].name.clone()),
            _ => return None,
        })
    }

    /// What the map says of the squadron craft `k` flies in, and the orders it can take.
    pub(super) fn squadron_info(&self, def: &StrategyDef, k: usize) -> (String, String, Vec<(String, Act)>) {
        let c = &self.campaign;
        let squad = c.squadron(k);
        let target = c.craft.get(k).and_then(|cr| cr.away).map_or(u32::MAX, |(id, _)| id);
        let to = match c.contacts.iter().find(|x| x.id == target) {
            _ if c.fighting(target) => "In battle.".to_string(),
            None if c.craft.get(k).is_some_and(|cr| cr.patrol.is_some()) => "On patrol.".into(),
            Some(x) => format!("On the way to: {}.", def.raids[x.raid].name),
            None => "Returning to base.".into(),
        };
        let mut text = to;
        for &j in &squad {
            let pilot = c.flown_by(def, j, "no pilot");
            let hull = c.craft[j].condition.map_or(100.0, |d| d[0] * 100.0);
            text += &format!("\n{} - {pilot} - hull {hull:.0} %", c.craft[j].name);
        }
        match c.craft.get(k).and_then(|cr| cr.fuel) {
            Some(h) if h <= 0.0 => text += "\nOut of fuel",
            // (Homeward it burns none, so the hours say nothing there.)
            Some(h) if target != u32::MAX => text += &format!("\nFuel for {:.0} hours", h.ceil()),
            _ => {}
        }
        let mut acts = Vec::new();
        // Orders it cannot take are not offered; the text says why.
        let orders = c.can_order(def, k);
        if let (Err(why), false) = (&orders, c.fighting(target)) {
            text += &format!("\nNo orders: {why}");
        }
        if !squad.is_empty() && !c.fighting(target) && orders.is_ok() {
            if target != u32::MAX {
                acts.push(("Return to base".into(), Act::Recall(k, false)));
                // The original's second button also drops the clock to its slowest.
                if def.clock.notices == NoticeClock::Ask {
                    acts.push(("Return to base (5 secs)".into(), Act::Recall(k, true)));
                }
            }
            acts.push(("Select new target".into(), Act::Retarget(k)));
            acts.push(("Patrol here".into(), Act::PatrolHere(k)));
        }
        ("Orders".into(), text, acts)
    }

    /// The click after "Select new target", at `at` on the map: a contact takes the squadron,
    /// anywhere else it goes on patrol.
    pub(super) fn redirect_to(&mut self, def: &StrategyDef, at: [f32; 2], sel: Option<Sel>) {
        let Some(k) = self.redirecting.take() else { return };
        let done = match sel {
            Some(Sel::Contact(id)) => self.campaign.redirect(def, k, id).map(|_| "New target set".to_string()),
            _ => {
                let (to, place) = self.place_at(at, sel);
                self.campaign.patrol_from_here(def, k, Some(to)).map(|_| format!("Going to patrol {place}"))
            }
        };
        self.say(done.unwrap_or_else(|e| e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn craft_are_taken_and_left_up_to_the_limit() {
        let mut p = vec![4];
        toggle(&mut p, 7, 2).unwrap();
        assert!(toggle(&mut p, 9, 2).unwrap_err().contains("At most 2"));
        toggle(&mut p, 4, 2).unwrap();
        toggle(&mut p, 9, 2).unwrap();
        assert_eq!(p, [7, 9]);
        toggle(&mut p, 1, 0).unwrap();
        assert_eq!(p.len(), 3, "0: no limit");
    }

    #[test]
    fn the_lead_goes_round_those_that_may_have_it() {
        let mut p = vec![4, 7, 9];
        let any = |_| true;
        assert_eq!([(); 3].map(|_| turn_to_next(&mut p, any)), [Some(7), Some(9), Some(4)]);
        assert_eq!(p, [4, 7, 9]);
        assert_eq!(turn_to_next(&mut p, |k| k == 9), Some(9));
        assert_eq!(turn_to_next(&mut p, |k| k == 9), Some(9), "the only one that carries it");
        assert_eq!((turn_to_next(&mut p, |_| false), turn_to_next(&mut [], any)), (None, None));
    }
}
