//! # A wingman's judgement: whom it attacks unasked, with what, and when it holds its fire
//!
//! [`super::ai`] flies a wingman and [`super::ai::WingOrder`] says what it was told. This
//! module fills in what a good pilot does without being told (`flight: {wing: …}`):
//!
//! - **Whom to attack** ([`pick`]): what can shoot before what cannot, the nearest first, and
//!   not what the leader or another wingman is already on while there is something else.
//!   Helpless ships that could be captured are left alone (or all of them: `spare_disabled`).
//! - **Helping to disable** ([`plan`]). While the leader fires a disabling beam (`effect:
//!   systems`) at a ship, a wingman on the same ship changes to its own disabling beam. One
//!   that has none shoots only until the shields are down, so that it does not destroy what
//!   the leader wants whole.
//! - **Stopping it again**. A craft that was disabled and has its engines going again
//!   (`flight.disabled`) is stopped in the same way, whatever the leader does, until it fires
//!   at a wingman: then it is destroyed like any other.
//! - **Care** ([`restrain`]): no shot with a friend in the line of fire, no missile where the
//!   warhead would catch a friend, at a target already doomed, or at one that cannot fight.
//!
//! The original's wing controller (`0x581174`, flight README §23, verified) does the first
//! part: every 3 s an idle wingman gets the nearest enemy that is neither disabled nor the
//! player's own target. The rest is this engine's.
//!
//! Like the rest of the AI these functions only read the world.

use super::ai::AiState;
use super::{targeting, Controls, LinkMode, Ship, ShipId, World, TICK};
use crate::content::behaviour::Selector;
use crate::content::rules::{BeamClass, DamageMode, Guidance, LeadersTarget, LinkModes, MissileId, Spare};

/// How a wingman goes about its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// With everything it has.
    Destroy,
    /// With this disabling beam mount alone.
    Disable(usize),
    /// With ordinary beams, until the shields are down.
    Strip,
}

/// True for a beam that puts systems out instead of holing the hull.
fn disables(b: &BeamClass) -> bool {
    b.damage_mode == DamageMode::Systems
}

/// Remembers what `id` is doing to its target, for its wingmen: a disabling shot marks the
/// target as wanted alive; an ordinary one, once the shields are down, means the opposite.
/// (While they are up any gun serves to strip them, so that changes nothing.)
pub fn note_shot(w: &mut World, id: ShipId, disabling: bool) {
    // A craft that was let live and now shoots at a wingman has had its chance.
    let at_wingman = w.get(id).filter(|s| s.wanted_whole && !s.disabled).and_then(|s| s.target).is_some_and(|t| {
        let behaviour = w.get(t).map(|o| &o.pilot);
        matches!(behaviour, Some(super::Pilot::Ai(a)) if a.behaviour == super::ai::Behaviour::Wingman)
    });
    if let Some(s) = w.get_mut(id).filter(|_| at_wingman) {
        s.wanted_whole = false;
    }
    let Some(me) = w.get(id) else { return };
    let Some(t) = me.target.and_then(|t| w.get(t).map(|s| (t, s))) else { return };
    let (target, s) = t;
    let hostile = w.rules.hostile(me.faction, s.faction);
    let wanted = me.disabling;
    let shields_down = bank_facing(s, me.position) <= w.rules.flight.wing.hold_shields * s.shield_max;
    // A station shrugs such beams off: nobody is disabling that.
    let can_be = !w.rules.ship(s.class).kind.is_static();
    let now = match disabling {
        true if hostile && can_be => Some(target),
        false if wanted == Some(target) && shields_down => None,
        _ => wanted,
    };
    if let Some(me) = w.get_mut(id) {
        me.disabling = now;
    }
}

/// The points of the shield bank a shot from `from` strikes.
fn bank_facing(s: &Ship, from: glam::Vec3) -> f32 {
    if (from - s.position).dot(s.forward()) >= 0.0 {
        s.shield_fore
    } else {
        s.shield_aft
    }
}

/// True when a wingman leaves `t` alone although it is hostile: it drifts helpless (and could
/// be captured, unless the rule is `spare_disabled: all`). Or its mission wants it spared. An order to attack it, given while it was already helpless, overrides that.
pub fn spared(w: &World, st: &AiState, t: ShipId) -> bool {
    let spares = |class: &crate::content::rules::ShipClass| match w.rules.flight.wing.spare_disabled {
        Spare::Never => false,
        Spare::Capturable => class.capturable,
        Spare::All => !class.kind.is_static(),
    };
    let told = |s: &Ship| s.spared || s.mount.and_then(|(hub, _, _)| w.get(hub)).is_some_and(|h| h.spared);
    st.cleared != Some(t) && w.get(t).is_some_and(|s| told(s) || s.disabled && spares(w.rules.ship(s.class)))
}

/// How soon a wingman would take `t`: 0 first; `None` = never of its own accord.
fn tier(w: &World, t: ShipId, leaders: Option<ShipId>, st: &AiState) -> Option<u8> {
    let s = w.get(t)?;
    let class = w.rules.ship(s.class);
    // Containers are left to those who want them whole.
    if class.cargo || st.ignoring == Some(t) || spared(w, st, t) {
        return None;
    }
    if s.disabled {
        return Some(4);
    }
    let rule = w.rules.flight.wing.leaders_target;
    let his = leaders == Some(t) && rule != LeadersTarget::Any;
    if his && rule == LeadersTarget::Never {
        return None;
    }
    // A gun's generator before the gun itself: it is bigger, softer, and stops the gun as well.
    let feeds = s.powers.is_some_and(|g| w.get(g).is_some_and(|g| !g.disabled));
    if w.ships.iter().any(|o| o.alive && o.powers == Some(t)) {
        return Some(2 + his as u8);
    }
    // Mines carry a warhead but do not come after anybody.
    let rounds = s.missiles.iter().any(|(_, n)| *n > 0);
    let fights = feeds || !class.beams.is_empty() || (rounds && class.max_speed > 1.0);
    Some(match (fights, his) {
        (true, false) => 0,
        (true, true) => 1,
        (false, false) => 2,
        (false, true) => 3,
    })
}

/// Whom wingman `me` attacks unasked, within `flight.ai.engage_radius` of its leader (anyone,
/// without a leader). It stays with its target, and looks round for a better one every
/// `flight.ai.retarget_every` seconds.
pub fn pick(
    w: &World,
    me: ShipId,
    leader: Option<ShipId>,
    st: &mut AiState,
    prefer: &[(Selector, f32)],
) -> Option<ShipId> {
    let lead = leader.and_then(|l| w.get(l));
    let leaders = lead.and_then(|l| l.target);
    let radius = w.rules.flight.ai.engage_radius;
    let in_reach = |t: ShipId, slack: f32| {
        lead.is_none_or(|l| w.ships[t.index as usize].position.distance(l.position) < radius * slack)
    };
    let hostiles = targeting::weighted_hostiles(w, me, prefer);
    // A little past the edge does not end a fight that is going on.
    let current = w
        .get(me)?
        .target
        .filter(|&t| hostiles.iter().any(|(h, _)| *h == t) && in_reach(t, 1.25) && tier(w, t, leaders, st).is_some());
    st.retarget_clock -= TICK;
    if current.is_some() && st.retarget_clock > 0.0 {
        return current;
    }
    // Wingmen look at different moments, so two of them do not both leave a shared target.
    st.retarget_clock = w.rules.flight.ai.retarget_every * (0.8 + 0.4 * ((me.index % 5) as f32 / 4.0));
    hostiles
        .into_iter()
        .filter(|&(t, _)| Some(t) == current || in_reach(t, 1.0))
        .filter_map(|(t, d)| {
            let crowd = 1.0 + super::tactics::attackers_on(w, t, Some(me)) as f32;
            // The present target counts as nearer: no hopping between two at the same distance.
            let stay = if Some(t) == current { 0.6 } else { 1.0 };
            Some((t, tier(w, t, leaders, st)?, d * crowd * stay))
        })
        .min_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)))
        .map(|(t, _, _)| t)
}

/// How `me` goes about `t`, given what its leader is doing to it.
pub fn plan(w: &World, me: &Ship, t: ShipId, leader: Option<ShipId>) -> Plan {
    let helping = leader.and_then(|l| w.get(l)).is_some_and(|l| l.disabling == Some(t) && l.target == Some(t));
    let again = w.get(t).is_some_and(|s| s.wanted_whole && !s.disabled);
    if !(w.rules.flight.wing.help_disable && (helping || again)) {
        return Plan::Destroy;
    }
    to_disable(w, me)
}

/// How `me` stops something without destroying it: with its disabling beam if it has one that
/// works, else by shooting its shields down for the others.
pub fn to_disable(w: &World, me: &Ship) -> Plan {
    let class = w.rules.ship(me.class);
    (0..class.beams.len())
        .filter(|&k| disables(w.rules.beam(class.beams[k])))
        .filter(|&k| super::combat::mount_rate(&w.rules, class, me, k) > 0.0)
        // Several of them take turns.
        .min_by(|&a, &b| me.beam_cooldown[a].total_cmp(&me.beam_cooldown[b]))
        .map_or(Plan::Strip, Plan::Disable)
}

/// Applies `plan` and a wingman's care to the controls `c` with which it would attack `t`.
/// `held` are its missile timers before this tick: a launch it holds back does not count.
pub fn restrain(w: &World, me: &Ship, t: ShipId, st: &mut AiState, plan: Plan, held: (f32, f64), c: &mut Controls) {
    let Some(target) = w.get(t) else { return };
    let rule = &w.rules.flight.wing;
    let class = w.rules.ship(me.class);
    let original = w.rules.flight.link_modes == LinkModes::Original;
    match plan {
        Plan::Disable(k) => {
            c.select_beam = Some(k);
            // The guns of this kind and no other.
            c.link = Some(if original { LinkMode::Linked } else { LinkMode::Unlinked });
            c.fire_missile = false;
        }
        Plan::Strip => {
            // What is already on its way counts, or the last salvo would go into the hull.
            let salvo: f32 = class.beams.iter().map(|b| w.rules.beam(*b)).map(|b| b.damage * b.shield_factor).sum();
            let coming: f32 = w
                .bolts
                .iter()
                .filter(|b| b.faction == me.faction && w.get(b.owner).is_some_and(|o| o.target == Some(t)))
                .map(|b| b.damage * b.shield_factor)
                .sum();
            c.fire_beams &= bank_facing(target, me.position) - coming - salvo >= rule.hold_shields * target.shield_max;
            c.fire_missile = false;
        }
        Plan::Destroy => {
            // Back from helping: the guns together again.
            if c.link.is_none() && me.link_mode == LinkMode::Unlinked {
                c.link = Some(LinkMode::Linked);
            }
            // A disabling beam does nothing to a station: take a gun that does.
            let hub = target.mount.is_none() && w.rules.ship(target.class).kind.is_static();
            let mount = c.select_beam.unwrap_or(me.next_mount) % class.beams.len().max(1);
            if hub && class.beams.get(mount).is_some_and(|b| disables(w.rules.beam(*b))) {
                c.select_beam = (0..class.beams.len())
                    .find(|&k| {
                        let b = w.rules.beam(class.beams[k]);
                        !disables(b) && b.psi.is_none() && super::combat::mount_rate(&w.rules, class, me, k) > 0.0
                    })
                    .or(c.select_beam);
            }
        }
    }
    if rule.match_missiles {
        c.select_rack = rack_for(w, me, target).filter(|r| *r != me.selected_rack);
    }
    if rule.careful {
        if c.fire_beams && friend_in_line(w, me, target) {
            c.fire_beams = false;
        }
        if c.fire_missile && !worth_a_missile(w, me, t, target) {
            c.fire_missile = false;
        }
    }
    if !c.fire_missile {
        // `attack` sets its timers when it decides to launch; undo that, and look again soon.
        if st.last_missile != held.1 {
            st.last_missile = held.1;
        }
        if st.missile_timer > held.0 {
            st.missile_timer = 0.5;
        }
        c.guide_missile = false;
    }
}

/// True when a friend is in, or close to, the line of fire at `target`.
fn friend_in_line(w: &World, me: &Ship, target: &Ship) -> bool {
    /// Room left beside a friend's craft, metres.
    const ROOM: f32 = 8.0;
    let nose = me.forward();
    let reach = me.position.distance(target.position);
    let friend = |s: &Ship| !w.rules.hostile(me.faction, s.faction);
    let craft = w.ships.iter().any(|s| {
        let shape = &w.shapes[s.class.0 as usize];
        let to = s.position - me.position;
        let ahead = to.dot(nose);
        s.alive
            && shape.mesh.is_none()
            && friend(s)
            && ahead > 1.0 // which leaves out the shooter itself
            && ahead < reach
            && (to - nose * ahead).length() < shape.radius + ROOM
    });
    // Large objects are tested by their hull: the sphere round a station is mostly empty.
    craft || {
        let from = me.position + nose * (w.shapes[me.class.0 as usize].radius + 1.0);
        let own = w.ships.iter().position(|s| std::ptr::eq(s, me)).map(|i| w.id_of(i));
        own.and_then(|id| super::combat::first_hit(w, from, me.position + nose * reach, id))
            .is_some_and(|(j, _)| friend(&w.ships[j]) && !std::ptr::eq(&w.ships[j], target))
    }
}

/// Whether to spend a missile on `t`: it can fight or is big, what is already on its way does
/// not suffice, and no friend is near enough to be caught by the warhead.
fn worth_a_missile(w: &World, me: &Ship, t: ShipId, target: &Ship) -> bool {
    let class = w.rules.ship(target.class);
    let big = class.kind.is_static() || w.shapes[target.class.0 as usize].mesh.is_some();
    if target.disabled || (!big && !super::tactics::armed(w, target)) {
        return false;
    }
    let coming: f32 = w
        .missiles
        .iter()
        .filter(|m| !m.decoy && m.faction == me.faction && m.target == Some(t))
        .map(|m| w.rules.missile(m.class).impact_damage)
        .sum();
    if coming >= target.hull + target.shield_fore.max(target.shield_aft) {
        return false;
    }
    let Some((m, _)) = me.missiles.get(me.selected_rack) else { return false };
    let m = w.rules.missile(*m);
    let burst = m.blast.map_or(m.proximity_radius, |(_, r)| r) + w.shapes[target.class.0 as usize].radius;
    // The shooter counts too: it may be close behind its own missile.
    !w.ships
        .iter()
        .any(|s| s.alive && !w.rules.hostile(me.faction, s.faction) && s.position.distance(target.position) < burst)
}

/// The missile rack that suits `target`: the heaviest warhead for something big, the nimblest
/// missile for a craft. Bombs and decoy ships are never chosen: those are the leader's to order.
fn rack_for(w: &World, me: &Ship, target: &Ship) -> Option<usize> {
    let big = w.rules.ship(target.class).kind.is_static() || w.shapes[target.class.0 as usize].mesh.is_some();
    let class = |m: MissileId| w.rules.missile(m);
    let usable = |k: &usize| {
        let (m, n) = me.missiles[*k];
        let c = class(m);
        n > 0
            && c.fuse <= 0.0
            && !matches!(c.guidance, Guidance::Doppelganger | Guidance::CloakedWait)
            && super::combat::rack_rate(&w.rules, me, *k) > 0.0
    };
    // (Rust: `max_by` keeps the last of equals, so go through the racks backwards to
    // prefer the first.)
    (0..me.missiles.len()).filter(usable).rev().max_by(|&a, &b| {
        let score = |k: usize| {
            let c = class(me.missiles[k].0);
            if big {
                c.impact_damage
            } else {
                c.turn_rate
            }
        };
        score(a).total_cmp(&score(b))
    })
}

#[cfg(test)]
mod tests;
