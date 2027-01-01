//! # Hyperspace portals in a battle
//!
//! Watches over the portals that stations hold open ([`crate::content::portal`]): how many of the
//! rings still stand, and when it has collapsed. That is all there is to simulate: nothing touches
//! a portal, and it does nothing to anybody. The renderer draws what is written here, and the
//! mission asks about the rings themselves.
//!
//! A battle without one has an empty list and does nothing here.

use super::{ShipId, SimEvent, World};
use glam::{Quat, Vec3};

/// One portal, open or collapsed.
#[derive(Debug, Clone, PartialEq)]
pub struct Portal {
    /// The station that holds it.
    pub hub: ShipId,
    /// Where the station is, or was when the portal collapsed.
    pub position: Vec3,
    pub rotation: Quat,
    /// Rings that stand, and how many there were.
    pub standing: usize,
    pub rings: usize,
    /// The battle time it collapsed.
    pub closed: Option<f64>,
}

/// How many modules of `hub` hold its portal open.
fn standing(w: &World, hub: ShipId) -> usize {
    let Some(p) = w.get(hub).and_then(|h| w.rules.ship(h.class).portal.as_ref()) else { return 0 };
    let holds = |s: &&super::Ship| {
        let id = &w.rules.ship(s.class).id;
        s.alive && s.mount.is_some_and(|m| m.0 == hub) && p.rings.iter().any(|r| r.eq_ignore_ascii_case(id))
    };
    w.ships.iter().filter(holds).count()
}

/// Opens the portal of a station that has just been placed with its modules, if its class has one
/// and at least one of the rings is there.
pub fn open(w: &mut World, hub: ShipId) {
    let Some(h) = w.get(hub).filter(|h| w.rules.ship(h.class).portal.is_some()) else { return };
    let (position, rotation) = (h.position, h.rotation);
    let rings = standing(w, hub);
    if rings > 0 {
        w.portals.push(Portal { hub, position, rotation, standing: rings, rings, closed: None });
    }
}

/// Counts the rings again, once a tick, after the modules of destroyed stations are gone too.
pub fn step(w: &mut World) {
    // (Rust: taken out of the world while it is worked on, so that the world can be read.)
    let mut list = std::mem::take(&mut w.portals);
    for p in list.iter_mut().filter(|p| p.closed.is_none()) {
        if let Some(h) = w.get(p.hub) {
            (p.position, p.rotation) = (h.position, h.rotation);
        }
        p.standing = standing(w, p.hub);
        if p.standing == 0 {
            p.closed = Some(w.time);
            w.events.push(SimEvent::PortalClosed { ship: p.hub, position: p.position });
        }
    }
    w.portals = list;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::{ModuleSlot, Ruleset};
    use crate::sim::test_support::{rules, shapes};
    use crate::sim::{ai, combat, Pilot};
    use std::sync::Arc;

    /// A `raider` that holds a portal open with three `fighter`s mounted on it.
    fn gate() -> (World, ShipId, Vec<ShipId>) {
        let mut r: Ruleset = (*rules()).clone();
        let (hub, ring) = (r.ship_id("raider").unwrap(), r.ship_id("fighter").unwrap());
        let text = "rings: [Fighter]\nmouth: {radius: 90m}\ntail: {at: [0, 0, 90], radius: 9m}\n";
        r.ships[hub.0 as usize].portal = Some(crate::content::portal::tests::portal(text).unwrap());
        r.ships[hub.0 as usize].modules =
            (0..3).map(|k| ModuleSlot { at: Some([0.0, 0.0, 30.0 * k as f32]), ..ModuleSlot::on("", ring) }).collect();
        let r = Arc::new(r);
        let mut w = World::new(r.clone(), shapes(&r), 1);
        let idle = Pilot::Ai(ai::AiState::new(ai::Behaviour::Idle, None, Vec3::ZERO));
        let id = w.spawn(hub, r.ship(hub).faction, "gate", Vec3::ZERO, Quat::IDENTITY, idle);
        w.spawn_modules(id, 0).unwrap();
        open(&mut w, id);
        let rings = w.live_ids().into_iter().filter(|m| *m != id).collect();
        (w, id, rings)
    }

    #[test]
    fn it_collapses_with_the_last_ring() {
        let (mut w, _, rings) = gate();
        assert_eq!((w.portals[0].standing, w.portals[0].rings), (3, 3));
        for (k, ring) in rings.iter().enumerate() {
            combat::blow_up(&mut w, *ring);
            w.step();
            assert_eq!((w.portals[0].standing, w.portals[0].closed.is_some()), (2 - k, k == 2));
        }
        let closes = |w: &World| w.events.iter().filter(|e| matches!(e, SimEvent::PortalClosed { .. })).count();
        assert_eq!(closes(&w), 1);
        w.step();
        assert_eq!(closes(&w), 0, "only once");
    }

    #[test]
    fn it_collapses_with_its_station() {
        let (mut w, hub, _) = gate();
        combat::blow_up(&mut w, hub);
        w.step();
        assert!(w.portals[0].closed.is_some());
    }

    #[test]
    fn a_station_without_rings_has_none() {
        let (mut w, hub, rings) = gate();
        w.portals.clear();
        rings.into_iter().for_each(|r| combat::blow_up(&mut w, r));
        open(&mut w, hub);
        assert!(w.portals.is_empty());
    }
}
