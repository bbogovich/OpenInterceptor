//! # Wear: what a battle leaves on a craft until it is home (`craft_damage.parts`)
//!
//! A craft that is ambushed on its way fights twice before anybody can work on it. The hull
//! has its own number ([`super::Craft::condition`]); this module keeps the rest: how whole each
//! gun, launcher and system still is, and whether the engine is gone. A craft without an engine
//! is [`adrift`](super::Craft::adrift): it is towed home, takes no orders and stays there until
//! it is repaired. At home everything mends at the hull's own pace.

use super::{Campaign, Craft};
use crate::content::strategy::StrategyDef;

/// What a battle left of a craft's parts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wear {
    /// The parts that are not whole: item or system ids and what is left of each (0..1), in
    /// the craft's order. Two guns of a kind are two entries.
    pub parts: Vec<(String, f32)>,
    /// The engine is destroyed.
    pub adrift: bool,
}

/// How whole every part must be again before a craft that was towed home may fly.
const FIT_TO_FLY: f32 = 0.5;

impl Craft {
    /// `mend` more of each part.
    pub(super) fn mend_parts(&mut self, mend: f32) {
        self.wear.iter_mut().for_each(|(_, left)| *left += mend);
        self.wear.retain(|(_, left)| *left < 1.0);
        self.adrift &= self.wear.iter().any(|(_, left)| *left < FIT_TO_FLY);
    }

    /// How many days its repair takes once it is at home; `None`: there is nothing to repair, or
    /// this campaign never repairs anything.
    pub fn repair_days(&self, def: &StrategyDef) -> Option<f32> {
        let rules = def.craft_damage.filter(|r| r.repair_per_day > 0.0)?;
        // (`[hull, shields, armour]`: where landing makes the shields and armour good, only the
        // hull takes time.)
        let kept = if rules.banks_on_landing { 1 } else { 5 };
        let banks = self.condition.iter().flat_map(|v| v[..kept].iter().copied());
        let least = banks.chain(self.wear.iter().map(|(_, left)| *left)).fold(1.0, f32::min);
        (least < 0.999).then(|| (1.0 - least) / rules.repair_per_day)
    }
}

impl Campaign {
    /// Craft `k` comes out of a battle like this. Called after [`Campaign::parts_lost`]: what
    /// left its slot there is not aboard any more.
    pub fn worn(&mut self, def: &StrategyDef, k: usize, wear: Wear) {
        if !def.craft_damage.is_some_and(|c| c.parts) || k >= self.craft.len() {
            return;
        }
        let gone = |id: &str, left: f32| def.parts_lost && left <= 0.0 && def.item(id).is_some();
        let craft = &mut self.craft[k];
        craft.wear = wear.parts;
        craft.wear.retain(|(id, left)| !gone(id, *left));
        craft.adrift = wear.adrift;
    }

    /// The craft of `party` that lost their engines are not going on: says so, and has the next
    /// of the others lead if the leader is one of them.
    pub(super) fn tow_home(&mut self, party: &[usize]) {
        let (towed, able): (Vec<usize>, Vec<usize>) = party.iter().partition(|&&k| self.craft[k].adrift);
        for &k in &towed {
            let text = format!("{} has lost its engine and is being towed home", self.craft[k].name);
            self.notices.push(text.clone());
            self.log(text);
        }
        if let (true, Some(&next)) = (towed.iter().any(|&k| self.craft[k].leads), able.first()) {
            towed.iter().for_each(|&k| self.craft[k].leads = false);
            self.craft[next].leads = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::save::{read, write, PackRef};
    use crate::content::strategy::tests::{build, SAMPLE};

    /// Two craft ambushed on their way home, in a campaign where damage stays.
    fn ambushed() -> (StrategyDef, Campaign, u32) {
        let text = SAMPLE.replace(
            "raids:\n",
            "raids:\n  lurkers: {mission: m2, faction: enemy, chance: 0%, target: system, speed: 100, strikes: false}\n",
        ) + "ambushes: {chance: 100%, gap: 4d, clear: 200, raids: [lurkers], missile_use: 30%}\n\
             craft_damage: {repair_per_day: 50%, shields_recover: yes, parts: yes, rounds_spent: in_flight}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        assert_eq!(d.ambushes.as_ref().unwrap().missile_use, 0.3);
        let mut c = Campaign::new(&d, 0, 5);
        for k in &mut c.craft {
            // (On patrol, so that there is somewhere to go on to.)
            (k.away, k.patrol, k.leads) = (Some((7, [1500.0, 0.0])), Some([1600.0, 0.0]), false);
        }
        c.craft[0].leads = true;
        c.spring_ambush(&d, 1.0, &mut Vec::new());
        let id = c.sprung.expect("an ambush");
        (d, c, id)
    }

    #[test]
    fn damage_goes_on_to_the_next_battle_but_shields_recover() {
        let (d, mut c, id) = ambushed();
        c.set_condition(&d, 1, [0.6, 0.1, 0.0, 0.5, 1.0]);
        c.worn(&d, 1, Wear { parts: vec![("radar".into(), 0.4)], adrift: false });
        c.battle_result(&d, id, "win", &[], 0);
        assert_eq!(c.craft[1].condition, Some([0.6, 1.0, 1.0, 0.5, 1.0]));
        assert_eq!(c.loadout(&d, 1).wear, [("radar".to_string(), 0.4)]);
        assert!(c.craft[1].patrol.is_some(), "it goes on");
        let packs = [PackRef { id: "default".into(), version: "1".into() }];
        let back = read(&write(&c, &d, "default", &packs), &d, &packs).unwrap();
        assert_eq!((&back.craft[1].wear, back.craft[1].adrift), (&c.craft[1].wear, false));
        // Only shields hurt: it is whole.
        c.set_condition(&d, 0, [1.0, 0.0, 0.0, 1.0, 1.0]);
        assert_eq!(c.craft[0].condition, None);
    }

    #[test]
    fn a_craft_without_an_engine_is_towed_home_and_the_others_go_on() {
        let (d, mut c, id) = ambushed();
        c.worn(&d, 0, Wear { parts: vec![("engine".into(), 0.0)], adrift: true });
        c.battle_result(&d, id, "win", &[], 0);
        assert_eq!(c.craft[0].away.unwrap().0, u32::MAX);
        assert!(c.craft[0].patrol.is_none() && c.craft[1].patrol.is_some());
        assert!(!c.craft[0].leads && c.craft[1].leads, "another leads");
        assert!(c.notices.iter().any(|n| n.contains("towed home")), "{:?}", c.notices);
        assert!(c.recall(&d, 0).is_err(), "it takes no orders");
        // At home it cannot start until the engine is half whole again: a day at 50 %.
        c.craft[0].away = None;
        c.craft[0].mend_parts(0.3);
        assert!(c.craft[0].adrift);
        c.craft[0].mend_parts(0.3);
        assert!(!c.craft[0].adrift && !c.craft[0].wear.is_empty());
        c.craft[0].mend_parts(0.5);
        assert!(c.craft[0].wear.is_empty());
    }

    #[test]
    fn missiles_fired_on_the_way_are_missing_until_the_craft_is_home() {
        let (mut d, mut c, _) = ambushed();
        let i = d.item("laser").unwrap();
        (d.items[i].rounds, d.items[i].kind) = (5, "missile".into());
        let hull = c.craft[0].hull;
        d.hulls[hull].slots = vec![("missile".into(), 1)];
        c.craft[0].fit = vec![("missile".into(), i)];
        let rounds = |c: &Campaign| c.loadout(&d, 0).missiles[0].1;
        c.rounds_left(&d, 0, &[("laser".into(), 2)]);
        assert_eq!(rounds(&c), 2);
        c.reload(&d, 0);
        assert_eq!(rounds(&c), 5, "for nothing");
        // One that fought over its own base is home already.
        c.craft[0].away = None;
        c.rounds_left(&d, 0, &[("laser".into(), 2)]);
        assert_eq!(rounds(&c), 5);
    }
}
