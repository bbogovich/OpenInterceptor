//! # Sending probes, and picking a mission's target on the map
//!
//! Both start in a dialog and end with a click on the map: the probe dialog lists the kinds
//! the current base has, and the click says where one goes; the launch dialog opened without
//! a target (`mission(choose)`) gathers the craft, and the click says what they fly against.

use super::*;

impl StrategyScreen {
    /// The probe dialog's list: each kind, how many the current base has, and how far it sees.
    pub(super) fn probe_rows(&self, def: &StrategyDef) -> Vec<Row> {
        let Some(rules) = def.probes.as_ref() else { return vec![Row::new("No probes".into(), Act::None)] };
        let c = &self.campaign;
        let row = |(kind, k): (usize, &crate::content::strategy::ProbeKind)| {
            let item = def.item(&k.item)?;
            let name = def.items[item].name.clone();
            let count = c.stock_at(self.base, item).to_string();
            let days = format!("{:.0}-{:.0}", k.life[0] / 24.0, k.life[1] / 24.0);
            let can = c.can_launch_probe(def, self.base, kind);
            let row = Row::new(name.clone(), Act::Probe(kind)).cells(vec![name, count, days]);
            Some(row.detail(can.err().unwrap_or_else(|| "Ready to launch.".into())))
        };
        rules.kinds.iter().enumerate().filter_map(row).collect()
    }

    /// Whether the next click on the map answers a question (where to, or what target).
    fn asking_the_map(&self) -> bool {
        self.probing.is_some() || self.targeting.is_some()
    }

    /// What the map waits to be told, shown for as long as it waits: a line that fades would
    /// leave a mission that seems to have been launched and was not.
    pub(super) fn waiting_for(&self) -> Option<String> {
        if let Some(craft) = &self.targeting {
            return Some(format!("Click a target or patrol region for {} (Esc: cancel)", self.craft_names(craft)));
        }
        if self.probing.is_some() {
            return Some("Click the probe's destination on the map (Esc: cancel)".into());
        }
        self.redirecting.map(|_| "Click the new target, or a region to patrol (Esc: cancel)".into())
    }

    /// `ANN-1, BO-2 and 3 more`: the ships of a mission, for a line of text.
    fn craft_names(&self, craft: &[usize]) -> String {
        let names: Vec<&str> =
            craft.iter().filter_map(|k| self.campaign.craft.get(*k)).map(|c| c.name.as_str()).collect();
        match names.as_slice() {
            [] => "nobody".into(),
            [one] => one.to_string(),
            [a, b] => format!("{a} and {b}"),
            [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
        }
    }

    /// Shows the map, on its widest level, with nothing over it.
    fn show_map(&mut self, def: &StrategyDef) {
        self.history = None;
        self.level = 0;
        self.speed = def.clock.on_event;
    }

    /// The orders of this module. `false`: another kind of order.
    pub(super) fn probe_act(&mut self, def: &StrategyDef, act: Act) -> bool {
        match act {
            Act::Probe(kind) => match self.campaign.can_launch_probe(def, self.base, kind) {
                Ok(()) => {
                    self.show_map(def);
                    self.probing = Some(kind);
                    self.flash = None;
                }
                Err(e) => self.say(e),
            },
            Act::SendProbe(kind, to) => {
                let sent = self.campaign.launch_probe(def, self.base, kind, to);
                self.say(sent.map_or_else(|e| e, |name| format!("{name} launched")));
            }
            // Asked first: it cannot be undone.
            Act::RetireProbe(p) => {
                if let Some(probe) = self.campaign.probes.list.get(p) {
                    self.confirm = Some((format!("Have {} destroy itself?", probe.name), Act::EndProbe(p)));
                }
            }
            Act::EndProbe(p) => {
                let done = self.campaign.retire_probe(def, p);
                if done.is_ok() {
                    self.sel = None;
                }
                self.say(done.map_or_else(|e| e, |name| format!("{name} has destroyed itself")));
            }
            Act::OpenBase(b) => {
                self.base = b;
                if let Some(h) = self.history.as_mut() {
                    h.push("bases");
                }
            }
            _ => return false,
        }
        true
    }

    /// `mission(choose)`: the launch dialog first, the target afterwards.
    pub(super) fn choose_mission(&mut self) {
        let Some(screen) = self.launch_screen.clone() else {
            self.say("Click a contact on the map to intercept it");
            return;
        };
        self.launching = Some(Act::PickTarget);
        self.picked.clear();
        if let Some(h) = self.history.as_mut() {
            h.open_dialog(&screen);
        }
    }

    /// The craft are chosen: the next click on the map is their target.
    pub(super) fn choose_target(&mut self, def: &StrategyDef, craft: Vec<usize>) {
        self.show_map(def);
        self.targeting = Some(craft);
        self.flash = None; // (what it waits for is on the screen: `waiting_for`)
    }

    /// Forgets a question put to the map. Returns whether there was one.
    pub(super) fn stop_asking(&mut self) -> bool {
        let was = self.asking_the_map() || self.placing || self.redirecting.is_some();
        (self.probing, self.targeting, self.placing, self.redirecting) = (None, None, false, None);
        was
    }

    /// A click on the map at `at` (map units), on `sel` if something is there. Returns
    /// whether it answered a question.
    pub(super) fn answer_on_map(&mut self, def: &StrategyDef, at: [f32; 2], sel: Option<Sel>) -> bool {
        if let Some(kind) = self.probing {
            // A click on a star means that star.
            let to = match sel {
                Some(Sel::System(s)) => self.campaign.systems[s].pos,
                _ => at,
            };
            match self.campaign.probe_reaches(def, self.base, to) {
                Ok(()) => {
                    self.probing = None;
                    let place = match sel {
                        Some(Sel::System(s)) => self.campaign.systems[s].name.clone(),
                        _ => "that point".into(),
                    };
                    self.confirm = Some((format!("Send the probe to {place}?"), Act::SendProbe(kind, to)));
                }
                Err(e) => self.say(e),
            }
            return true;
        }
        let Some(craft) = self.targeting.clone() else { return false };
        let sent = match sel {
            Some(Sel::Contact(id)) => self.campaign.intercept(def, id, &craft),
            Some(Sel::Alien(place)) => self.campaign.assault(def, place, &craft).map(|_| ()),
            // Anywhere else the squadron can patrol (a click on a star means its place).
            _ => {
                let (to, place) = self.place_at(at, sel);
                self.confirm = Some((format!("Send {} to patrol {place}?", self.craft_names(&craft)), Act::Patrol(to)));
                return true;
            }
        };
        match sent {
            Ok(()) => {
                self.targeting = None;
                self.say(format!("{} craft launched", craft.len()));
            }
            // (Refused, the question stays open: another target may be in reach.)
            Err(e) => self.say(e),
        }
        true
    }

    /// The point a click on the map means, and what to call it.
    pub(super) fn place_at(&self, at: [f32; 2], sel: Option<Sel>) -> ([f32; 2], String) {
        match sel {
            Some(Sel::System(s)) => (self.campaign.systems[s].pos, format!("around {}", self.campaign.systems[s].name)),
            _ => (at, "this region".into()),
        }
    }

    /// The probes the current base could send to the star at `pos`, for the star's menu.
    pub(super) fn probes_to(&self, def: &StrategyDef, pos: [f32; 2], acts: &mut Vec<(String, Act)>) {
        let Some(rules) = def.probes.as_ref() else { return };
        let (c, base) = (&self.campaign, self.base);
        if c.bases.is_empty() || c.probe_reaches(def, base, pos).is_err() {
            return;
        }
        let ready = |k: &usize| c.can_launch_probe(def, base, *k).is_ok();
        for kind in (0..rules.kinds.len()).filter(ready) {
            if let Some(item) = def.item(&rules.kinds[kind].item) {
                acts.push((format!("Send a {}", def.items[item].name), Act::SendProbe(kind, pos)));
            }
        }
    }

    /// What the map says of probe `p`.
    pub(super) fn probe_info(&self, def: &StrategyDef, p: usize) -> (String, String, Vec<(String, Act)>) {
        let c = &self.campaign;
        let Some(probe) = c.probes.list.get(p) else { return ("Probe".into(), "Gone.".into(), Vec::new()) };
        let state = if probe.caught {
            "Caught by a star's pull"
        } else if probe.corner.is_some() || probe.pos == probe.dest {
            "On station"
        } else {
            "On its way"
        };
        let days = ((probe.expires - c.hours) / 24.0).max(0.0).ceil();
        let mut acts = Vec::new();
        if def.probes.as_ref().is_some_and(|r| r.retire) {
            acts.push(("Retire".to_string(), Act::RetireProbe(p)));
        }
        let mut text = format!("{state}. It will last {days:.0} more days.");
        if let Some(at) = c.probe_charts_at(def, p) {
            let when = ((at - c.hours) / 24.0).ceil();
            let unit = if when == 1.0 { "day" } else { "days" };
            text += &format!(" It will have charted the lanes here in {when:.0} {unit}.");
        }
        (probe.name.clone(), text, acts)
    }

    /// The name of the probe that is selected on the map, if one is.
    pub(super) fn chosen_probe(&self) -> Option<String> {
        let Some(Sel::Probe(p)) = self.sel else { return None };
        self.campaign.probes.list.get(p).map(|x| x.name.clone())
    }

    /// Selects the probe that was selected before time went on: they are known by their place
    /// in the list, which moves up when one before them is lost.
    pub(super) fn keep_probe(&mut self, name: Option<String>) {
        if let Some(name) = name {
            self.sel = self.campaign.probes.list.iter().position(|p| p.name == name).map(Sel::Probe);
        }
    }

    /// The probes and what they see, drawn on the map.
    pub(super) fn draw_probes(
        &self,
        def: &StrategyDef,
        at: &dyn Fn([f32; 2]) -> Vec2,
        line: &dyn Fn(Vec2, Vec2, f32, Color),
        inside: &dyn Fn(Vec2) -> bool,
        s: f32,
        shift: &dyn Fn(Sel) -> Vec2,
    ) {
        for (i, probe) in self.campaign.probes.list.iter().enumerate() {
            let p = at(probe.pos);
            // The circle of what it sees, as short lines so that the map's edge cuts it.
            let r = self.campaign.probe_range(def, i) * s;
            let rim = |k: u32| p + Vec2::from_angle(k as f32 / 32.0 * std::f32::consts::TAU) * r;
            for k in 0..32 {
                line(rim(k), rim(k + 1), 1.0, Color::new(0.2, 0.6, 0.6, 0.5));
            }
            if probe.corner.is_none() {
                line(p, at(probe.dest), 1.0, Color::new(0.4, 0.8, 0.9, 0.5));
            }
            let p = p + shift(Sel::Probe(i));
            if inside(p) {
                draw_poly(p.x, p.y, 4, 4.0, 0.0, Color::new(0.4, 0.9, 1.0, 1.0));
                if self.sel == Some(Sel::Probe(i)) {
                    draw_circle_lines(p.x, p.y, 10.0, 2.0, YELLOW);
                }
            }
        }
    }
}
