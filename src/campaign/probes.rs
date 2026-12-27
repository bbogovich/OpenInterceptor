//! # Probes: sensors the player sends out
//!
//! The rules are `content::strategy`'s `probes:`. A probe leaves a base's stores, flies in a
//! straight line to its point on the map and watches from there until its time is up. The
//! campaign asks [`Campaign::sees`] whether a point is watched: by a base or by a probe.

use super::{distance, travel, Campaign, Event, NoticeKind};
use crate::content::strategy::{MapKind, ProbeKind, StrategyDef};

/// A probe in flight, or on station.
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub name: String,
    /// Index into `probes.kinds`.
    pub kind: usize,
    pub pos: [f32; 2],
    /// The point it was sent to.
    pub dest: [f32; 2],
    /// The corner of its circle it flies to (`None`: still on its way out).
    pub corner: Option<u32>,
    /// A hazard has caught it: it drifts to `dest`, and is lost there.
    pub caught: bool,
    /// The hours it was launched and its time is up.
    pub launched: f64,
    pub expires: f64,
    /// Lanes it has put on the chart.
    pub charted: u32,
}

impl Probe {
    /// The hour the share `after` of its life is over (`probes.charts_after`).
    pub fn charts_at(&self, after: f32) -> f64 {
        self.launched + (self.expires - self.launched) * after as f64
    }
}

/// The campaign's probes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Probes {
    pub list: Vec<Probe>,
    /// Ever launched, for their names.
    pub sent: u32,
}

impl Campaign {
    /// How far probe `p` sees.
    pub fn probe_range(&self, def: &StrategyDef, p: usize) -> f32 {
        probe_kind(def, self.probes.list[p].kind).map_or(0.0, |k| k.sensors)
    }

    /// Whether one of the player's probes has the point `at` in its range.
    pub fn probe_sees(&self, def: &StrategyDef, at: [f32; 2]) -> bool {
        (0..self.probes.list.len()).any(|p| distance(self.probes.list[p].pos, at) <= self.probe_range(def, p))
    }

    /// Whether the point `at` is in the range of a base, a probe or a craft under way.
    pub fn sees(&self, def: &StrategyDef, at: [f32; 2]) -> bool {
        (0..self.bases.len()).any(|b| distance(self.base_pos(b), at) <= self.sensor_range(def, b))
            || self.probe_sees(def, at)
            || self.craft_see(def, at)
            || self.outpost_sees(def, at)
    }

    /// Whether base `b` can launch a probe of `kind` now; the error says why not.
    pub fn can_launch_probe(&self, def: &StrategyDef, b: usize, kind: usize) -> Result<(), String> {
        let rules = def.probes.as_ref().ok_or("There are no probes in this campaign")?;
        let k = rules.kinds.get(kind).ok_or("No such probe")?;
        let base = self.bases.get(b).ok_or("No base to launch from")?;
        if base.ready_at > self.hours {
            return Err(format!("{} is not finished", base.name));
        }
        if let Some(group) = &rules.module {
            let fits = |m: &super::ModuleInst| &def.modules[m.module].group == group && m.working(self.hours);
            if !base.modules.iter().any(fits) {
                let name = def.modules.iter().find(|m| &m.group == group).map_or(group.as_str(), |m| m.name.as_str());
                return Err(format!("{} needs a working {name} module", base.name));
            }
        }
        let item = def.item(&k.item).ok_or("No such probe")?;
        let name = &def.items[item].name;
        if self.stock_at(b, item) == 0 {
            return Err(format!("{} has no {name} in store", base.name));
        }
        if rules.max > 0 && self.probes.list.len() >= rules.max as usize {
            let hint = if rules.retire { ": retire one to send another" } else { "" };
            return Err(format!("There are already {} probes out{hint}", rules.max));
        }
        let same = self.probes.list.iter().filter(|p| p.kind == kind).count();
        if k.max > 0 && same >= k.max as usize {
            return Err(format!("There are already {} of the {name} out", k.max));
        }
        Ok(())
    }

    /// Whether a probe can be sent from base `b` to the point `to`.
    pub fn probe_reaches(&self, def: &StrategyDef, b: usize, to: [f32; 2]) -> Result<(), String> {
        let rules = def.probes.as_ref().ok_or("There are no probes in this campaign")?;
        let far = |limit: Option<f32>, from: [f32; 2]| limit.is_some_and(|r| distance(from, to) > r);
        if far(rules.within, self.map_middle(def)) {
            return Err("That is beyond the edge of the map".into());
        }
        if far(rules.reach, self.base_pos(b)) {
            return Err(format!("That is out of reach of {}", self.bases[b].name));
        }
        Ok(())
    }

    /// Sends a probe of `kind` from base `b` to the point `to`. Returns its name.
    pub fn launch_probe(&mut self, def: &StrategyDef, b: usize, kind: usize, to: [f32; 2]) -> Result<String, String> {
        self.can_launch_probe(def, b, kind)?;
        self.probe_reaches(def, b, to)?;
        let k = probe_kind(def, kind).ok_or("No such probe")?;
        let item = def.item(&k.item).ok_or("No such probe")?;
        if !self.take_stock(b, item, 1) {
            return Err("None in store".into());
        }
        let [least, most] = k.life;
        let expires = self.hours + (least + (most - least) * self.roll()) as f64;
        self.probes.sent += 1;
        let name = format!("{} {}", def.items[item].name, self.probes.sent);
        self.probes.list.push(Probe {
            name: name.clone(),
            kind,
            pos: self.base_pos(b),
            dest: to,
            corner: None,
            caught: false,
            charted: 0,
            launched: self.hours,
            expires,
        });
        self.log(format!("{name} launched from {}", self.bases[b].name));
        Ok(name)
    }

    /// Probe `p` destroys itself on the player's order (`probes.retire`), which makes room for
    /// another. Nothing of it comes back. Returns its name.
    pub fn retire_probe(&mut self, def: &StrategyDef, p: usize) -> Result<String, String> {
        if !def.probes.as_ref().is_some_and(|r| r.retire) {
            return Err("Probes cannot be retired".into());
        }
        if p >= self.probes.list.len() {
            return Err("That probe is gone".into());
        }
        let name = self.probes.list.remove(p).name;
        self.log(format!("{name} was retired"));
        Ok(name)
    }

    /// The middle of the map: of a generated one's size, else of its systems' extent.
    fn map_middle(&self, def: &StrategyDef) -> [f32; 2] {
        if let MapKind::Generated { size, .. } = &def.map.kind {
            return [size[0] / 2.0, size[1] / 2.0];
        }
        std::array::from_fn(|i| {
            let at = || self.systems.iter().map(|s| s.pos[i]);
            let (lo, hi) = (at().fold(f32::MAX, f32::min), at().fold(f32::MIN, f32::max));
            if lo > hi {
                0.0
            } else {
                (lo + hi) / 2.0
            }
        })
    }

    /// Moves the probes, and drops those whose time is up or that a hazard has swallowed.
    pub(super) fn step_probes(&mut self, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
        let Some(rules) = def.probes.as_ref() else { return };
        // Taken out while they move, so that the rest of the campaign can be read meanwhile.
        let mut list = std::mem::take(&mut self.probes.list);
        let mut lost = Vec::new();
        list.retain_mut(|p| {
            let Some(k) = rules.kinds.get(p.kind) else { return false };
            if p.caught {
                if travel(&mut p.pos, p.dest, rules.hazard_pull * dt as f32) {
                    let hole = self.systems.iter().find(|s| s.pos == p.dest);
                    let what = hole.map_or("star".into(), |s| s.class.replace('_', " "));
                    lost.push(format!("{} was pulled into a {what}", p.name));
                    return false;
                }
            } else if fly(p, k, dt as f32) {
                // Only where the journey ends: one may fly past a hazard unharmed.
                let near = |s: &&super::StarSystem| {
                    rules.hazards.contains(&s.class) && distance(s.pos, p.pos) <= rules.hazard_radius
                };
                if let Some(h) = self.systems.iter().find(near) {
                    (p.dest, p.corner, p.caught) = (h.pos, None, true);
                }
            }
            if p.expires <= self.hours {
                lost.push(format!("{} has reached the end of its life", p.name));
            } else {
                return true;
            }
            false
        });
        self.probes.list = list;
        for t in lost {
            self.log(t.clone());
            events.push(Event::Notice(t, NoticeKind::Other));
        }
    }

    /// Testbed (`--map-demo`): a probe of each kind near the first base.
    pub fn stage_probes(&mut self, def: &StrategyDef) {
        let (Some(rules), false) = (def.probes.as_ref(), self.bases.is_empty()) else { return };
        let at = self.base_pos(0);
        for (kind, k) in rules.kinds.iter().enumerate() {
            let side = if kind % 2 == 0 { 1.0 } else { -1.0 };
            let pos = [at[0] + side * k.sensors * 1.6, at[1] + k.sensors];
            let (name, expires) = (format!("Probe {}", kind + 1), self.hours + 500.0);
            let launched = self.hours;
            self.probes.list.push(Probe {
                name,
                kind,
                pos,
                dest: pos,
                corner: None,
                caught: false,
                launched,
                expires,
                charted: 0,
            });
        }
    }
}

/// The rules of probe kind `kind`.
fn probe_kind(def: &StrategyDef, kind: usize) -> Option<&ProbeKind> {
    def.probes.as_ref()?.kinds.get(kind)
}

/// Moves `p` for `dt` hours: out to its point, then round its circle, if it has one.
/// Returns whether it reached its point just now.
fn fly(p: &mut Probe, k: &ProbeKind, dt: f32) -> bool {
    let Some(corner) = p.corner else {
        let under_way = p.pos != p.dest;
        let there = travel(&mut p.pos, p.dest, k.speed * dt);
        if there && k.patrol.is_some() {
            p.corner = Some(0);
        }
        return there && under_way;
    };
    let Some(way) = k.patrol else { return false };
    let angle = std::f32::consts::TAU * corner as f32 / way.points as f32;
    let to = [p.dest[0] + way.radius * angle.cos(), p.dest[1] + way.radius * angle.sin()];
    if travel(&mut p.pos, to, way.speed * dt) {
        p.corner = Some((corner + 1) % way.points);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    /// The sample campaign with two kinds of probe, two of each in store, and its first system
    /// far from everything else.
    fn campaign(extra: &str) -> (StrategyDef, Campaign) {
        let text = SAMPLE.replace("items:\n", "items:\n  eye: {kind: probe, cost: 10}\n  hound: {kind: probe, cost: 10}\n")
            + &format!(
                "star_classes: {{yellow: {{color: [1, 1, 0]}}}}\nprobes:\n  max: 3\n{extra}  kinds:\n    eye: {{sensors: 200, life: [10d, 10d], speed: 100}}\n    \
                 hound: {{sensors: 50, life: [20d, 30d], speed: 100, max: 1, patrol: {{radius: 40, points: 4, speed: 10}}}}\n"
            );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        for item in ["eye", "hound"] {
            c.add_stock(0, d.item(item).unwrap(), 2);
        }
        (d, c)
    }

    fn beside(c: &Campaign, by: f32) -> [f32; 2] {
        let [x, y] = c.base_pos(0);
        [x + by, y]
    }

    #[test]
    fn a_retired_probe_makes_room_for_another() {
        let (d, mut c) = campaign("  retire: yes\n");
        c.add_stock(0, d.item("eye").unwrap(), 9);
        let to = beside(&c, 500.0);
        for _ in 0..3 {
            c.launch_probe(&d, 0, 0, to).unwrap();
        }
        let full = c.launch_probe(&d, 0, 0, to).unwrap_err();
        assert!(full.contains("retire one"), "{full}");
        let name = c.probes.list[1].name.clone();
        assert_eq!(c.retire_probe(&d, 1).unwrap(), name);
        assert!(c.probes.list.len() == 2 && c.probes.list.iter().all(|p| p.name != name));
        c.launch_probe(&d, 0, 0, to).unwrap();
        assert!(c.retire_probe(&d, 7).is_err());

        // Only where the rules allow it.
        let (d, mut c) = campaign("");
        c.launch_probe(&d, 0, 0, to).unwrap();
        assert!(c.retire_probe(&d, 0).is_err() && c.probes.list.len() == 1);
    }

    #[test]
    fn a_probe_flies_out_watches_and_wears_out() {
        let (d, mut c) = campaign("");
        let to = beside(&c, 5000.0);
        assert!(!c.sees(&d, to));
        let name = c.launch_probe(&d, 0, 0, to).unwrap();
        assert!(name.ends_with(" 1"), "{name}");
        assert_eq!(c.stock_at(0, d.item("eye").unwrap()), 1);
        c.advance(&d, 49.0);
        assert!(c.probes.list[0].pos[0] < to[0], "still on its way");
        c.advance(&d, 2.0);
        assert_eq!(c.probes.list[0].pos, to);
        assert!(c.probe_sees(&d, to) && c.sees(&d, beside(&c, 5190.0)) && !c.sees(&d, beside(&c, 5210.0)));
        let events = c.advance(&d, 240.0);
        assert!(c.probes.list.is_empty() && !c.sees(&d, to));
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("end of its life"))));
    }

    #[test]
    fn a_patrol_keeps_to_its_circle() {
        let (d, mut c) = campaign("");
        let to = beside(&c, 100.0);
        c.launch_probe(&d, 0, 1, to).unwrap();
        for _ in 0..100 {
            c.advance(&d, 1.0);
        }
        let p = &c.probes.list[0];
        assert!(p.corner.is_some() && distance(p.pos, to) <= 40.5 && distance(p.pos, to) > 20.0, "{p:?}");
    }

    #[test]
    fn what_stops_a_launch_is_said() {
        let (d, mut c) = campaign("  reach: 500\n");
        let near = beside(&c, 10.0);
        assert!(c.launch_probe(&d, 0, 0, beside(&c, 600.0)).unwrap_err().contains("out of reach"));
        c.launch_probe(&d, 0, 1, near).unwrap();
        assert!(c.can_launch_probe(&d, 0, 1).unwrap_err().contains("already 1"));
        c.launch_probe(&d, 0, 0, near).unwrap();
        c.launch_probe(&d, 0, 0, near).unwrap();
        assert!(c.can_launch_probe(&d, 0, 0).unwrap_err().contains("in store"));
        c.add_stock(0, d.item("eye").unwrap(), 1);
        assert!(c.can_launch_probe(&d, 0, 0).unwrap_err().contains("already 3 probes"));
    }

    #[test]
    fn a_hazard_draws_in_a_probe_sent_near_it_and_saves_keep_it() {
        let (d, mut c) = campaign("  hazards: [yellow]\n  hazard_radius: 30\n  hazard_pull: 10\n");
        let far = c.systems.iter().map(|s| s.pos[0]).fold(0.0, f32::max) + 900.0;
        for s in &mut c.systems {
            s.class = "red".into();
        }
        c.systems[0].class = "yellow".into();
        c.systems[0].pos = [far, 0.0];
        let away = [far - 400.0, 5.0];
        c.probes.list.push(Probe {
            name: "A".into(),
            kind: 0,
            pos: [far - 50.0, 20.0],
            dest: [far, 20.0],
            corner: None,
            caught: false,
            charted: 0,
            launched: 0.0,
            expires: 1e6,
        });
        c.probes.list.push(Probe {
            name: "B".into(),
            kind: 1,
            pos: away,
            dest: away,
            corner: Some(2),
            caught: false,
            charted: 0,
            launched: 0.0,
            expires: 1e6,
        });
        // One that flies past the hazard to a place beyond it.
        let past = [far + 900.0, 0.0];
        c.probes.list.push(Probe {
            name: "C".into(),
            kind: 0,
            pos: away,
            dest: past,
            corner: None,
            caught: false,
            charted: 0,
            launched: 0.0,
            expires: 1e6,
        });
        c.advance(&d, 1.0);
        assert!(c.probes.list[0].caught && c.probes.list.len() == 3, "{:?}", c.probes.list);
        let back = crate::campaign::save::read(&crate::campaign::save::write(&c, &d, "t", &[]), &d, &[]).unwrap();
        assert_eq!(back.probes, c.probes);
        let events = c.advance(&d, 20.0);
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t == "A was pulled into a yellow")));
        assert_eq!(c.probes.list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["B", "C"]);
        // (The clock stops at the notice.)
        c.advance(&d, 20.0);
        assert_eq!(c.probes.list[1].pos, past);
    }
}
