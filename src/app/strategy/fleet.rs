//! # Capital ships on the strategy screens
//!
//! A capital ship is one of the campaign's bases that moves (`campaign::capital`), so the
//! screens about "the current base" — its hangar, its stores, its modules — show a ship as
//! they show a base. What is only true of ships is here: the fleet and what the yards have
//! to sell (`source: fleet`), fitting modules (`source: refit`), giving craft another home
//! (`source: wings`), and the orders given on the map.

use super::*;
use crate::campaign::capital::Duty;

/// An order about a capital ship. (`Act` wraps it, as the other lists' orders are its own.)
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ShipOrder {
    /// Buy one of base type `0`, delivered to the current base or the nearest that is not
    /// a ship itself.
    Buy(usize),
    /// Choose a destination on the map for ship `0`, or send it to system `1`.
    Send(usize),
    SendTo(usize, usize),
    Duty(usize, Duty),
    /// Build module `0` at the base, as a part for a ship.
    Part(usize),
    /// Fit part `1` of base `0` to the ship.
    Fit(usize, usize),
    /// Make base `1` the home of craft `0`.
    Home(usize, usize),
}

impl ShipOrder {
    /// The label of its button.
    pub(super) fn label(self) -> &'static str {
        match self {
            ShipOrder::Buy(_) => "Buy",
            ShipOrder::Send(_) | ShipOrder::SendTo(..) => "Send",
            ShipOrder::Duty(_, Duty::Escort) => "Escort duty",
            ShipOrder::Duty(_, Duty::Station) => "Hold station",
            ShipOrder::Part(_) => "Build",
            ShipOrder::Fit(..) => "Fit",
            ShipOrder::Home(..) => "Station here",
        }
    }
}

/// `n` days, the last one begun counted whole.
fn days(hours: f64) -> String {
    match (hours / 24.0).ceil().max(1.0) as u32 {
        1 => "1 day".into(),
        n => format!("{n} days"),
    }
}

/// Where ship `b` is and what it is doing, in a few words.
pub(super) fn whereabouts(c: &Campaign, def: &StrategyDef, b: usize) -> String {
    let base = &c.bases[b];
    if base.ready_at > c.hours {
        return format!("Due in {}", days(base.ready_at - c.hours));
    }
    if let Some(h) = c.voyage(def, b) {
        let end = base.ship.as_ref().and_then(|s| s.route.last());
        let to = end.and_then(|p| c.systems.iter().find(|s| s.pos == *p)).map_or("open space", |s| s.name.as_str());
        return format!("To {to}, {}", days(h as f64));
    }
    c.systems[base.system].name.clone()
}

fn duty_name(duty: Duty) -> &'static str {
    match duty {
        Duty::Station => "Station",
        Duty::Escort => "Escort",
    }
}

/// The ship the fleet's lists are about: the current base if it is one, else the first ship
/// lying with it.
fn chosen_ship(c: &Campaign, base: usize) -> Option<usize> {
    let is_ship = |b: usize| c.bases.get(b).is_some_and(|x| x.ship.is_some());
    if is_ship(base) {
        return Some(base);
    }
    (0..c.bases.len()).find(|&b| is_ship(b) && c.alongside(base, b))
}

/// The base that builds for `ship`: the current base if it is not a ship, else the one the
/// ship lies at, else the first.
fn yard(c: &Campaign, base: usize) -> Option<usize> {
    let fixed = |b: &usize| c.bases[*b].ship.is_none();
    let all = || (0..c.bases.len()).filter(fixed);
    all().find(|b| *b == base).or_else(|| all().find(|b| c.alongside(*b, base))).or_else(|| all().next())
}

/// `source: fleet`: the player's capital ships, then what the yards have to sell. The
/// cells: name, where it is or how many are for sale, duty or price.
pub(super) fn fleet(c: &mut Campaign, def: &StrategyDef, base: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    for b in (0..c.bases.len()).filter(|&b| c.bases[b].ship.is_some()) {
        let bt = &def.base_types[c.bases[b].base_type];
        let (Some(cap), Some(ship)) = (bt.capital.as_ref(), c.bases[b].ship.as_ref()) else { continue };
        let (name, place, duty) = (c.bases[b].name.clone(), whereabouts(c, def, b), duty_name(ship.duty));
        let wrecked = c.bases[b].modules.iter().filter(|m| m.wrecked).count();
        let craft = c.craft.iter().filter(|x| x.base == b).count();
        let mut detail =
            format!("{name}, {}: {place}\nHull {:.0} %", bt.name, 100.0 * c.bases[b].hull / bt.hull.max(1.0));
        detail += &format!(", {} modules", c.bases[b].modules.len());
        if wrecked > 0 {
            detail += &format!(" ({wrecked} wrecked)");
        }
        let bays = c.hangar(def, b);
        if bays > 0 {
            detail += &format!(", {craft} of {bays} craft");
        }
        detail += &format!("\nUpkeep {} a month", money(cap.upkeep as f64));
        if c.holds_system(def, b) {
            detail += &format!("\nHolds {}", c.systems[c.bases[b].system].name);
        }
        // In its cell only the star it makes for; how long it takes is in the detail box.
        let short = place.split(',').next().unwrap_or_default().to_string();
        let choose = if b == base || !c.workplace(def, b) { Act::None } else { Act::SelectBase(b) };
        let mark = if b == base { "> " } else { "" };
        let mut row = Row::new(format!("{mark}{name} - {} - {place} - {duty}", bt.name), choose)
            .cells(vec![format!("{mark}{name}"), short, duty.into()])
            .detail(detail);
        row.shows = Some(cap.class.clone());
        if c.bases[b].ready_at <= c.hours {
            row = row.with(ShipOrder::Send(b).label(), Act::Ship(ShipOrder::Send(b)));
            if cap.escort {
                let other = if ship.duty == Duty::Escort { Duty::Station } else { Duty::Escort };
                let order = ShipOrder::Duty(b, other);
                row = row.with(order.label(), Act::Ship(order));
            }
        }
        rows.push(row);
    }
    for t in (0..def.base_types.len()).filter(|&t| def.base_types[t].capital.is_some()) {
        let bt = &def.base_types[t];
        let Some(cap) = &bt.capital else { continue };
        if !c.available(def, &format!("base_types.{}", bt.id)) {
            continue;
        }
        let price = money(c.ship_price(def, t));
        let offer = c.offers.get(t).copied().unwrap_or_default();
        // One that is never for sale (`stock: 0`) comes by other ways.
        if cap.stock == 0 && offer.count == 0 {
            continue;
        }
        let next = offer.next_at.map(|at| days(at - c.hours));
        let stock = match (offer.count, &next) {
            _ if !c.earth_open(def) => "None to be had".into(),
            (0, Some(n)) => format!("Next in {n}"),
            (0, None) => "None to be had".into(),
            (n, _) => format!("{n} for sale"),
        };
        let mut detail = format!(
            "{} for {price}, here {} after it is ordered\nUpkeep {} a month",
            bt.name,
            days(bt.build_time as f64),
            money(cap.upkeep as f64)
        );
        let places: Vec<String> =
            bt.limits.iter().filter(|(_, n)| *n > 0).map(|(g, n)| format!("{n} {}", g.replace('_', " "))).collect();
        if !places.is_empty() {
            detail += &format!("\nRoom for: {}", places.join(", "));
        }
        let act = if offer.count > 0 && c.earth_open(def) { Act::Ship(ShipOrder::Buy(t)) } else { Act::None };
        let mut row = Row::new(format!("{} - {stock} - {price}", bt.name), act)
            .cells(vec![format!("New {}", bt.name.to_lowercase()), stock, price])
            .detail(detail);
        row.shows = Some(cap.class.clone());
        rows.push(row);
    }
    if rows.is_empty() {
        rows.push(Row::new("No capital ships".into(), Act::None));
    }
    rows
}

/// `source: refit`: the ship's modules, the parts built for one at the base, and what the
/// base can build. The cells: module, state, price.
pub(super) fn refit(c: &mut Campaign, def: &StrategyDef, base: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    let ship = chosen_ship(c, base);
    let Some(yard) = yard(c, base) else { return vec![Row::new("No base to build at".into(), Act::None)] };
    let limit = |g: &str| match ship {
        Some(s) => def.base_types[c.bases[s].base_type].limit(g),
        None => def.base_types.iter().filter(|t| t.capital.is_some()).map(|t| t.limit(g)).max().unwrap_or(0),
    };
    let row = |m: usize, what: String, state: String, price: String, act: Act| {
        let md = &def.modules[m];
        let effects: Vec<String> = md.effects.iter().map(|(k, v)| format!("{} {v}", k.replace('_', " "))).collect();
        let mut row = Row::new(format!("{what} - {state} {price}"), act)
            .cells(vec![what, state, price])
            .detail(format!("{} ({}) {}", md.name, md.group.replace('_', " "), effects.join(", ")));
        row.about = Some(Act::Build(m));
        row
    };
    if let Some(s) = ship {
        for (mi, m) in c.bases[s].modules.iter().enumerate() {
            let state = if m.wrecked { "Wrecked" } else { "Aboard" };
            let what = format!("{}: {}", c.bases[s].name, def.modules[m.module].name);
            let mut r = row(m.module, what, state.into(), String::new(), Act::None);
            // (Repairs and dismantling are of the current base's modules.)
            if s == base {
                if m.wrecked {
                    let cost = money((def.modules[m.module].cost * def.repair_share) as f64);
                    r.cells[2] = cost;
                    r = r.with("Repair", Act::Repair(mi));
                }
                r = r.with("Dismantle", Act::Dismantle(mi));
            }
            rows.push(r);
        }
    }
    for (k, p) in c.bases[yard].parts.iter().enumerate() {
        let left = p.ready_at - c.hours;
        let state = if left > 0.0 { days(left) } else { "Ready to fit".into() };
        let act = if left > 0.0 { Act::None } else { Act::Ship(ShipOrder::Fit(yard, k)) };
        let what = format!("{}: {}", c.bases[yard].name, def.modules[p.module].name);
        rows.push(row(p.module, what, state, String::new(), act));
    }
    let wanted: Vec<usize> = (0..def.modules.len()).filter(|&m| limit(&def.modules[m].group) > 0).collect();
    for m in wanted {
        if c.available(def, &format!("modules.{}", def.modules[m].id)) {
            let md = &def.modules[m];
            let what = format!("Build a {}", md.name);
            rows.push(row(m, what, days(md.build_time as f64), money(md.cost as f64), Act::Ship(ShipOrder::Part(m))));
        }
    }
    rows
}

/// `source: wings`: every craft and where it lives; one from elsewhere can be given the
/// current base or ship as its home. The cells: craft, home, state.
pub(super) fn wings(c: &Campaign, def: &StrategyDef, base: usize) -> Vec<Row> {
    let mut order: Vec<usize> = (0..c.craft.len()).collect();
    order.sort_by_key(|&k| c.craft[k].base != base);
    let mut rows: Vec<Row> = order
        .into_iter()
        .map(|k| {
            let cr = &c.craft[k];
            let home = c.bases.get(cr.base).map_or("-".into(), |b| b.name.clone());
            let state = if cr.away.is_some() { "Out" } else { "In the hangar" };
            let act =
                if cr.base == base || cr.away.is_some() { Act::None } else { Act::Ship(ShipOrder::Home(k, base)) };
            let mut row = Row::new(format!("{} - {home} - {state}", cr.name), act)
                .cells(vec![cr.name.clone(), home, state.into()])
                .detail(format!("{} ({})", cr.name, def.hulls[cr.hull].name));
            row.about = Some(Act::AssignPilot(k));
            row
        })
        .collect();
    if rows.is_empty() {
        rows.push(Row::new("No craft".into(), Act::None));
    }
    rows
}

/// `--map-demo`: one capital ship of each type in commission at the first base, the last of
/// them on its way to system `to`, and one module of each kind built for them; and what the
/// story would bring in time: ships delivered and missions that wait.
pub(super) fn demo(c: &mut Campaign, def: &StrategyDef, to: Option<usize>) {
    let story = def.story.events.iter().flat_map(|e| &e.actions);
    let brought: Vec<_> = story.filter(|a| matches!(a.name, "deliver" | "assignment")).cloned().collect();
    c.apply_actions(def, &brought, &mut Vec::new());
    let funds = c.money;
    c.money = f64::MAX / 2.0;
    for t in (0..def.base_types.len()).filter(|&t| def.base_types[t].capital.is_some()) {
        let _ = c.buy_ship(def, t, 0);
    }
    for m in 0..def.modules.len() {
        let _ = c.build_part(def, 0, m);
    }
    c.money = funds;
    c.stage_colonies(def);
    c.stage_probes(def);
    let (now, mut last) = (c.hours, None);
    for (b, base) in c.bases.iter_mut().enumerate() {
        base.parts.iter_mut().for_each(|p| p.ready_at = now);
        if base.ship.is_some() {
            base.ready_at = now;
            // (One the story brings stays with the base.)
            let sold = def.base_types[base.base_type].capital.as_ref().is_some_and(|c| c.stock > 0);
            last = sold.then_some(b).or(last);
        }
    }
    // The first ship gets the first few parts it has room for.
    if let Some(ship) = (0..c.bases.len()).find(|&b| c.bases[b].ship.is_some()) {
        let mut k = 0;
        while k < c.bases[0].parts.len() {
            if c.fit_part(def, 0, k, ship).is_err() {
                k += 1;
            }
        }
    }
    if let (Some(b), Some(s)) = (last, to) {
        let _ = c.sail(def, b, s);
        if let Some(ship) = c.bases[b].ship.as_mut().filter(|x| !x.route.is_empty()) {
            // Part of the way there.
            ship.pos = std::array::from_fn(|i| ship.pos[i] + (ship.route[0][i] - ship.pos[i]) * 0.4);
        }
    }
}

impl StrategyScreen {
    /// Carries out an order about a ship.
    pub(super) fn ship_act(&mut self, def: &StrategyDef, order: ShipOrder) {
        let base = self.base.min(self.campaign.bases.len().saturating_sub(1));
        let c = &mut self.campaign;
        let done = match order {
            ShipOrder::Buy(t) => match yard(c, base) {
                Some(at) => c.buy_ship(def, t, at).map(|()| {
                    let b = c.bases.last().map(|b| format!("{} is on her way from Earth", b.name));
                    b.unwrap_or_default()
                }),
                None => Err("there is no base to deliver it to".into()),
            },
            ShipOrder::Send(b) => {
                // The map, as for a new base's site; the next star clicked is the place.
                self.sailing = Some(b);
                (self.level, self.history, self.menu_open) = (0, None, false);
                Ok(format!("Click the star to send {} to", c.bases[b].name))
            }
            ShipOrder::SendTo(b, s) => c.sail(def, b, s).map(|()| match c.voyage(def, b) {
                Some(h) => format!("{} is under way: {}", c.bases[b].name, days(h as f64)),
                None => format!("{} is there already", c.bases[b].name),
            }),
            ShipOrder::Duty(b, duty) => {
                c.set_duty(def, b, duty).map(|()| format!("{}: {}", c.bases[b].name, duty_name(duty).to_lowercase()))
            }
            ShipOrder::Part(m) => match yard(c, base) {
                Some(at) => c
                    .build_part(def, at, m)
                    .map(|()| format!("{} is building a {}", c.bases[at].name, def.modules[m].name)),
                None => Err("there is no base to build it at".into()),
            },
            ShipOrder::Fit(at, part) => match chosen_ship(c, base) {
                Some(ship) => c.fit_part(def, at, part, ship).map(|()| "Fitted".into()),
                None => Err(format!("no ship lies at {}", c.bases[at].name)),
            },
            ShipOrder::Home(k, to) => c
                .station_craft(def, k, to)
                .map(|()| format!("{} is now stationed at {}", c.craft[k].name, c.bases[to].name)),
        };
        match done {
            Ok(said) => self.say(said),
            Err(e) => self.say(e),
        }
    }

    /// The click after "Send": a star is where the ship goes, anything else leaves it.
    pub(super) fn sail_to(&mut self, def: &StrategyDef, sel: Sel) {
        let Some(b) = self.sailing.take() else { return };
        match sel {
            Sel::System(s) if b < self.campaign.bases.len() => self.ship_act(def, ShipOrder::SendTo(b, s)),
            _ => self.say("That is no star: orders unchanged"),
        }
    }

    /// What the map says of ship `b` and the orders it can take.
    pub(super) fn ship_info(&self, def: &StrategyDef, b: usize) -> (String, String, Vec<(String, Act)>) {
        let c = &self.campaign;
        let (Some(cap), Some(ship)) = (c.capital(def, b), c.bases[b].ship.as_ref()) else {
            return ("Ship lost".into(), String::new(), Vec::new());
        };
        let bt = &def.base_types[c.bases[b].base_type];
        let text = format!(
            "{}. {}. {}. Hull {:.0} %.",
            bt.name,
            whereabouts(c, def, b),
            duty_name(ship.duty),
            100.0 * c.bases[b].hull / bt.hull.max(1.0)
        );
        let mut acts = vec![("Send".to_string(), Act::Ship(ShipOrder::Send(b)))];
        if cap.escort {
            let other = if ship.duty == Duty::Escort { Duty::Station } else { Duty::Escort };
            acts.push((ShipOrder::Duty(b, other).label().into(), Act::Ship(ShipOrder::Duty(b, other))));
        }
        if b != self.base && c.workplace(def, b) {
            acts.push((format!("Make {} current", c.bases[b].name), Act::SelectBase(b)));
        }
        (c.bases[b].name.clone(), text, acts)
    }

    /// What system `s`'s menu says of the ships there, and the orders about ships it adds.
    pub(super) fn ships_at(&self, def: &StrategyDef, s: usize, text: &mut String, acts: &mut Vec<(String, Act)>) {
        let c = &self.campaign;
        for b in (0..c.bases.len()).filter(|&b| c.bases[b].ship.is_some() && c.bases[b].system == s) {
            if c.under_way(b) {
                continue;
            }
            let bt = &def.base_types[c.bases[b].base_type];
            *text += &format!(" {} ({}) lies here.", c.bases[b].name, bt.name);
            if b == self.base {
                acts.push((format!("Send {} away", c.bases[b].name), Act::Ship(ShipOrder::Send(b))));
            } else if c.workplace(def, b) {
                acts.push((format!("Make {} current", c.bases[b].name), Act::SelectBase(b)));
            }
        }
        // The ship the player is working with can be called here at once.
        let here = |b: usize| c.bases[b].system == s && !c.under_way(b);
        if c.capital(def, self.base).is_some() && !here(self.base) {
            let order = ShipOrder::SendTo(self.base, s);
            acts.push((format!("Send {} here", c.bases[self.base].name), Act::Ship(order)));
        }
    }

    /// The player's squadrons on their way: the icon of an X-COM plan, a faint line back to
    /// their base and a brighter one along the way ahead. On the minimap, a point and the lines.
    pub(super) fn draw_squadrons(
        &self,
        def: &StrategyDef,
        at: &dyn Fn([f32; 2]) -> Vec2,
        inside: &dyn Fn(Vec2) -> bool,
        line: &dyn Fn(Vec2, Vec2, f32, Color),
        k: f32,
        shift: &dyn Fn(Sel) -> Vec2,
    ) {
        let c = &self.campaign;
        let blue = Color::new(0.45, 0.8, 1.0, 1.0);
        for (craft, pos) in c.squadrons_out() {
            let (lead, p) = (craft[0], at(pos) + shift(Sel::Craft(craft[0])));
            let home = c.base_pos(c.craft[lead].base);
            let ahead = c.way_ahead(def, lead);
            // On the way home both lines would lie on each other.
            if ahead.last() != Some(&home) {
                line(at(home), p, 1.0, Color { a: 0.3, ..blue });
            }
            // The line ends where its target is drawn, which may be beside a star.
            let target = c.craft[lead].away.map_or(Vec2::ZERO, |(id, _)| shift(Sel::Contact(id)));
            let mut from = p;
            for (n, q) in ahead.iter().enumerate() {
                let to = at(*q) + if n + 1 == ahead.len() { target } else { Vec2::ZERO };
                line(from, to, 1.5, Color { a: 0.7, ..blue });
                from = to;
            }
            if !inside(p) {
                continue;
            }
            match self.marker_tex[3].as_ref().filter(|_| !self.minimap) {
                Some(t) => {
                    let (w, h) = (t.width() * k, t.height() * k);
                    let params = DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() };
                    // A ring sets it off from the base's icon, which it leaves slowly.
                    draw_circle_lines(p.x, p.y, 6.0 * k, 1.5 * k, blue);
                    draw_texture_ex(t, p.x - w / 2.0, p.y - h / 2.0, WHITE, params);
                }
                None if self.look.is_some() && !self.minimap => {
                    let aim = c.craft[lead].away.and_then(|(id, _)| c.contacts.iter().find(|x| x.id == id));
                    draw_rocket(p, heading(pos, ahead.first().copied(), aim.map(|x| x.pos), home), blue);
                }
                None => draw_circle(p.x, p.y, if self.minimap { 1.5 * k } else { 3.5 * k }, blue),
            }
            if !self.minimap && craft.iter().any(|x| self.sel == Some(Sel::Craft(*x))) {
                let ring = if self.look.is_some() { ROCKET_RING + 4.0 } else { 10.0 * k };
                draw_circle_lines(p.x, p.y, ring, 2.0, YELLOW);
            }
        }
    }

    /// The capital ships on the map: an icon (`markers: {ship: …}`, else a small hull) beside
    /// the star they lie at, or on their way with the rest of it as a line.
    pub(super) fn draw_ships(
        &self,
        at: &dyn Fn([f32; 2]) -> Vec2,
        inside: &dyn Fn(Vec2) -> bool,
        line: &dyn Fn(Vec2, Vec2, f32, Color),
        star: f32,
        k: f32,
    ) {
        let c = &self.campaign;
        // How many ships each system has had drawn, so that they lie side by side.
        let mut berth = vec![0u8; c.systems.len()];
        for (b, base) in c.bases.iter().enumerate() {
            let Some(ship) = &base.ship else { continue };
            let colour = if b == self.base { Color::new(0.4, 1.0, 0.5, 1.0) } else { Color::new(0.45, 0.8, 1.0, 1.0) };
            let mut p = at(ship.pos);
            let mut nose = vec2(1.0, 0.0);
            if let Some(first) = ship.route.first() {
                nose = (at(*first) - p).normalize_or(nose);
                let mut from = p;
                for q in &ship.route {
                    line(from, at(*q), 1.5, Color { a: 0.5, ..colour });
                    from = at(*q);
                }
            } else {
                let clear = if self.look.is_some() { 5.0 } else { 9.0 };
                p += vec2(star + clear * k, -(star + 2.0 * k) - 6.0 * k * berth[base.system] as f32);
                berth[base.system] = berth[base.system].saturating_add(1);
            }
            if !inside(p) {
                continue;
            }
            // One still on its way from Earth is only an outline.
            let faint = if base.ready_at > c.hours { 0.45 } else { 1.0 };
            match &self.marker_tex[5] {
                Some(t) => {
                    let (w, h) = (t.width() * k, t.height() * k);
                    let params = DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() };
                    draw_texture_ex(t, p.x - w / 2.0, p.y - h / 2.0, Color { a: faint, ..WHITE }, params);
                }
                None => {
                    // Half its length: on a map with a look of its own, a little more than a mark.
                    let l = self.look.as_ref().map_or(7.0, |x| x.mark * 1.5) * k;
                    let side = vec2(-nose.y, nose.x) * l * 0.75;
                    // An arrowhead, its stern cut out to a notch, on a dark edge.
                    let arrow = |s: f32, c: Color| {
                        let (tip, notch) = (p + nose * l * s, p - nose * l * 0.35 * s);
                        for wing in [side, -side] {
                            draw_triangle(tip, notch, p - nose * l * s + wing * s, c);
                        }
                    };
                    arrow(1.35, Color::new(0.02, 0.03, 0.08, 0.9 * faint));
                    arrow(1.0, Color { a: faint, ..colour });
                }
            }
            if self.sel == Some(Sel::Ship(b)) {
                draw_circle_lines(p.x, p.y, 11.0 * k, 2.0, YELLOW);
            }
        }
    }
}

/// Which way the nose of a squadron at `pos` points: along its course, else at what it is
/// after, else away from its base. (Places on the map: up on the screen is -y, as there.)
fn heading(pos: [f32; 2], next: Option<[f32; 2]>, target: Option<[f32; 2]>, home: [f32; 2]) -> Vec2 {
    let here = Vec2::from(pos);
    let ways = [next, target].into_iter().flatten().map(|q| Vec2::from(q) - here).chain([here - Vec2::from(home)]);
    // (One it has already reached gives no direction.)
    ways.filter(|v| v.length() > 1.0).map(|v| v.normalize()).next().unwrap_or(vec2(0.0, -1.0))
}

/// The ring round a squadron's rocket, screen pixels. A contact's triangle, in the same pixels,
/// is 12 wide: the player's own craft stand out just a little more.
const ROCKET_RING: f32 = 7.5;

/// A squadron's mark on a map with a look of its own: a small rocket flying along `nose`, in
/// a ring.
fn draw_rocket(p: Vec2, nose: Vec2, colour: Color) {
    let side = nose.perp();
    // `along` the rocket from its middle, and `out` to one side.
    let at = |along: f32, out: f32| p + (nose * along + side * out) * (ROCKET_RING / 9.0);
    draw_circle(p.x, p.y, ROCKET_RING, Color::new(0.02, 0.03, 0.08, 0.8));
    draw_circle_lines(p.x, p.y, ROCKET_RING, 1.5, colour);
    let (tip, tail) = (at(7.0, 0.0), at(-3.5, 0.0));
    for s in [1.0, -1.0] {
        // Half the hull, widest a third of the way back, and the fin on its side.
        draw_triangle(tip, at(1.5, 2.0 * s), tail, colour);
        draw_triangle(at(1.5, 2.0 * s), at(-3.5, 1.5 * s), tail, colour);
        draw_triangle(at(-0.5, 1.8 * s), at(-6.0, 4.5 * s), at(-3.5, 1.2 * s), colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{checkout_dirs, Content, ContentConfig};

    /// The default campaign, rich, as its screen.
    fn screen() -> (Content, StrategyScreen) {
        let config = ContentConfig { pack_dirs: checkout_dirs(), no_original: true, ..Default::default() };
        let content = Content::load(&config).unwrap();
        let mut c = Campaign::new(content.rules.strategy.as_ref().unwrap(), 0, 1);
        c.money = 1e9;
        (content, StrategyScreen::from_campaign(c))
    }

    #[test]
    fn a_squadrons_rocket_points_where_it_flies() {
        let (pos, home) = ([100.0, 100.0], [0.0, 100.0]);
        // Along its course first; then at its target; standing on it, away from the base.
        assert_eq!(heading(pos, Some([100.0, 0.0]), Some([200.0, 100.0]), home), vec2(0.0, -1.0));
        assert_eq!(heading(pos, None, Some([50.0, 100.0]), home), vec2(-1.0, 0.0));
        assert_eq!(heading(pos, Some(pos), Some(pos), home), vec2(1.0, 0.0));
        assert_eq!(heading(home, None, None, home), vec2(0.0, -1.0));
    }

    /// Presses the button `label` of the first row whose text contains `text`.
    fn press(s: &mut StrategyScreen, def: &StrategyDef, tab: Tab, text: &str, label: &str) {
        s.tab = tab;
        let rows = s.rows(def);
        let row = rows.iter().find(|r| r.text.contains(text) && r.acts.iter().any(|(l, _)| *l == label));
        let row = row.unwrap_or_else(|| panic!("no {label} on '{text}' in {:?}", rows.iter().map(|r| &r.text)));
        let act = row.acts.iter().find(|(l, _)| *l == label).unwrap().1;
        s.act(def, act);
    }

    fn pass(s: &mut StrategyScreen, def: &StrategyDef, days: usize) {
        for _ in 0..days * 4 {
            s.campaign.contacts.clear(); // no raids in this test
            s.campaign.advance(def, 6.0);
        }
    }

    #[test]
    fn a_carrier_is_bought_fitted_manned_and_sent_from_its_lists() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        press(&mut s, def, Tab::Fleet, "Carrier", "Buy");
        let ship = s.campaign.bases.len() - 1;
        let rows = s.rows(def);
        assert!(rows.iter().any(|r| r.text.contains("Next in")), "the only one was sold");
        assert!(rows.iter().all(|r| r.cells.len() == 3 || r.acts.is_empty()));
        press(&mut s, def, Tab::Refit, "Hangar", "Build");
        pass(&mut s, def, 14);
        // Alongside, so what the base built can be fitted from the base's own list.
        press(&mut s, def, Tab::Refit, "Hangar - Ready", "Fit");
        assert!(s.campaign.bases[ship].modules.iter().any(|m| def.modules[m.module].name == "Hangar"));
        let name = s.campaign.bases[ship].name.clone();
        press(&mut s, def, Tab::Fleet, &name, "Select");
        assert_eq!(s.base, ship);
        press(&mut s, def, Tab::Wings, "hangar", "Station here");
        assert_eq!(s.campaign.craft.iter().filter(|c| c.base == ship).count(), 1);
        // Sent by the star clicked next.
        press(&mut s, def, Tab::Fleet, &name, "Send");
        assert_eq!(s.sailing, Some(ship));
        let to = (0..s.campaign.systems.len()).find(|&k| k != s.campaign.bases[ship].system).unwrap();
        s.sail_to(def, Sel::System(to));
        assert!(s.campaign.under_way(ship));
        assert!(whereabouts(&s.campaign, def, ship).contains(&s.campaign.systems[to].name));
        // On the map it is a thing of its own, with its orders.
        s.sel = Some(Sel::Ship(ship));
        let (title, _, acts) = s.info(def);
        assert!(title == name && acts.iter().any(|(l, _)| l == "Send"));
    }

    #[test]
    fn a_star_with_only_a_ship_can_still_have_a_base_and_no_ship_is_a_site_to_build() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let to = (0..s.campaign.systems.len()).find(|&k| k != s.campaign.bases[0].system).unwrap();
        press(&mut s, def, Tab::Fleet, "Frigate", "Buy");
        pass(&mut s, def, 5);
        let b = s.campaign.bases.len() - 1;
        let ship = s.campaign.bases[b].ship.as_mut().unwrap();
        ship.pos = s.campaign.systems[to].pos;
        s.campaign.bases[b].system = to;
        s.sel = Some(Sel::System(to));
        s.price_bases(def);
        let (_, text, acts) = s.info(def);
        assert!(text.contains("lies here"), "{text}");
        let build: Vec<&String> = acts.iter().filter(|(_, a)| matches!(a, Act::NewBase(..))).map(|(l, _)| l).collect();
        assert!(build.len() == 1 && !build[0].contains("Carrier"), "{build:?}");
        let name = s.campaign.bases[b].name.clone();
        press(&mut s, def, Tab::Fleet, &name, "Escort duty");
        assert_eq!(s.campaign.bases[b].ship.as_ref().unwrap().duty, Duty::Escort);
    }

    /// Choosing the rival's outpost chooses its star too, so that zooming in opens the system
    /// the outpost is in and not the one looked at before.
    #[test]
    fn a_rivals_outpost_stands_for_its_system() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        s.campaign.aliens.outposts.clear();
        assert_eq!(s.system_of(def, Sel::Alien(AlienPlace::Outpost(0))), None, "gone");
        s.campaign.aliens.outposts.push(crate::campaign::aliens::AlienOutpost { system: 1, founded: 0.0, opps: 0 });
        assert_eq!(s.system_of(def, Sel::Alien(AlienPlace::Outpost(0))), Some(1));
        assert_eq!(s.system_of(def, Sel::System(2)), Some(2));
        assert_eq!(s.system_of(def, Sel::Craft(0)), None);
    }

    /// Two fingers move the map with them, a pinch zooms about the cursor and leaves the point
    /// under it alone, and a small pinch does not leave a system's view.
    #[test]
    fn two_fingers_move_the_map_and_a_pinch_zooms_it() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        s.levels.0.clear();
        (s.open_at, s.level) = (Some(3.0), 0);
        let map = [0.0, 0.0, 400.0, 300.0];
        let touch = |x: f32, pinch: f32| Input {
            mouse: vec2(120.0, 80.0),
            fingers: Some(vec2(x, 0.0)),
            pinch,
            ..Default::default()
        };
        let before = s.map_view(map);
        s.touch_map(def, map, &touch(30.0, 0.0));
        let after = s.map_view(map);
        assert!((after.1.x - before.1.x - 30.0).abs() < 0.01 && after.0 == before.0, "{before:?} {after:?}");
        let under = |(k, o): (f32, Vec2)| (vec2(120.0, 80.0) - o) / k;
        s.touch_map(def, map, &touch(0.0, 0.1));
        let zoomed = s.map_view(map);
        assert!((zoomed.0 / after.0 - 1.1).abs() < 1e-3);
        assert!(under(zoomed).distance(under(after)) < 0.01);
        // Inside a system: out only after enough of a pinch.
        (s.system, s.level) = (Some(0), 1);
        s.touch_map(def, map, &touch(50.0, -0.1));
        assert!(s.inside_one());
        s.touch_map(def, map, &touch(0.0, -0.2));
        assert!(!s.inside_one());
    }

    /// An attacked survey ship: the launch dialog offers every ready craft of the base, those
    /// chosen fly together, and leaving the dialog leaves the question open.
    #[test]
    fn a_defence_is_flown_by_the_craft_the_player_chooses() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let ready = launch::ready(&s.campaign, def, s.base);
        assert!(ready.len() >= 3, "the start has three: {ready:?}");
        let survey = crate::campaign::logistics::Survey {
            system: 1,
            pos: [0.0, 0.0],
            route: Vec::new(),
            home: [0.0, 0.0],
            returning: false,
            attacked: true,
            ambush_in: None,
            held: true,
            condition: 1.0,
            raider: None,
        };
        s.campaign.logistics.surveys.push(survey);
        let what = PendingBattle::Survey(0);
        s.survey = Some(0);
        s.launch_screen = Some("launch".into());
        s.history = Some(crate::app::history::History::new("bridge", 9));
        assert!(s.defend(def, what) && s.defending());
        assert_eq!(s.picked, ready, "all are chosen to begin with");
        assert!(s.launch_value(def, "target").unwrap().contains("survey ship"));
        assert!(s.cancel_mission() && !s.defending());
        assert!(s.survey == Some(0) && s.departing.is_none(), "still to be answered");

        // Chosen again, one left at home.
        assert!(s.defend(def, what));
        s.act(def, Act::Pick(ready[1]));
        s.launch_mission(def);
        let (mission, party, pending) = s.departing.take().unwrap();
        assert_eq!((party.len(), pending), (ready.len() - 1, what));
        let Some(Next::CampaignBattle { carry, .. }) = s.fly_defence(def, mission, party, pending) else { panic!() };
        assert_eq!(carry.squadron.len(), ready.len() - 2, "the player's craft and its wingmen");
        assert!(carry.squadron.iter().all(|m| m.craft != ready[1]));
        assert!(s.survey.is_none());

        // Nobody can fly: it is settled without the player.
        s.campaign.pilots.clear();
        assert!(!s.defend(def, what));
    }

    /// The closest view is of the star the chosen probe is at, not of the system chosen before;
    /// a probe between the stars has none.
    #[test]
    fn zooming_in_on_a_probe_opens_the_star_it_is_at() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let home = s.campaign.bases[0].system;
        let star = (0..s.campaign.systems.len()).find(|&k| k != home && s.can_open(def, k)).unwrap();
        let [x, y] = s.campaign.systems[star].pos;
        s.campaign.probes.list.push(crate::campaign::probes::Probe {
            name: "P".into(),
            kind: 0,
            pos: [x + 0.5, y],
            dest: [x + 0.5, y],
            corner: None,
            caught: false,
            launched: 0.0,
            expires: 1e6,
            charted: 0,
        });
        let probe = Sel::Probe(s.campaign.probes.list.len() - 1);
        (s.system, s.sel) = (Some(home), Some(probe));
        assert_eq!(s.star_to_open(def), Some(star));
        s.campaign.probes.list.last_mut().unwrap().pos = [x + 1e6, y];
        assert_eq!(s.star_to_open(def), None, "out in space: not the system chosen before");
        s.sel = Some(Sel::System(star));
        assert_eq!(s.star_to_open(def), Some(star));
    }

    /// A probe is retired only after a yes, and a selected one stays selected when another
    /// that was sent before it is lost.
    #[test]
    fn a_probe_is_retired_by_name_and_after_a_question() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        s.campaign.stage_probes(def);
        assert_eq!(s.campaign.probes.list.len(), 2);
        s.sel = Some(Sel::Probe(1));
        let name = s.chosen_probe();
        s.campaign.probes.list.remove(0);
        s.keep_probe(name.clone());
        assert_eq!(s.sel, Some(Sel::Probe(0)));

        let (_, _, acts) = s.info(def);
        assert_eq!(acts, [("Retire".to_string(), Act::RetireProbe(0))]);
        s.act(def, acts[0].1);
        assert_eq!(s.campaign.probes.list.len(), 1, "it is asked first");
        let (text, yes) = s.confirm.take().unwrap();
        assert!(text.contains(&name.unwrap()));
        s.act(def, yes);
        assert!(s.campaign.probes.list.is_empty() && s.sel.is_none());
    }

    /// Ships chosen for a mission without a target are named for as long as the map waits for
    /// one, and again in the question before they leave.
    #[test]
    fn a_mission_without_a_target_says_who_waits() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let name = s.campaign.craft[0].name.clone();
        assert_eq!(s.waiting_for(), None);
        s.targeting = Some(vec![0]);
        assert!(s.waiting_for().unwrap().contains(&name));
        assert!(s.answer_on_map(def, [0.0, 0.0], Some(Sel::System(0))));
        assert!(s.confirm.as_ref().unwrap().0.contains(&name), "{:?}", s.confirm);
        assert!(s.targeting.is_some(), "it waits on until the answer is yes");
        assert!(s.stop_asking() && s.waiting_for().is_none());
    }
}
