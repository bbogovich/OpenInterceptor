//! `claim:` of a mission: a big ship that drifts helpless, and the sides that race to dock with it
//! (what happens in the battle is in [`crate::mission`], `claim.rs`).

use super::super::schema::{f, Field, Get, Ty, Unit};

/// One side's recovery craft. Roles are indices. They come one kind after another: the rescue
/// ship, then the shuttles, then the tugs, each only when nobody of the kind before is left.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimSide {
    /// The faction the ship belongs to once they have it.
    pub faction: String,
    /// Docks once and does everything: takes the ship over and gets it going.
    pub rescue: Option<usize>,
    /// Two of these must dock: the first takes the ship over, the second gets it going.
    pub shuttles: Option<usize>,
    /// These tow it out, if there are enough of them.
    pub tugs: Option<usize>,
    /// The grapplers the player has brought along are this side's tugs too.
    pub grapplers: bool,
    /// Seconds until its first craft come, if not the claim's own `first`.
    pub first: Option<f32>,
    /// The messages when the ship becomes theirs, and when its engines run; `{name}`: the ship.
    pub taken: Option<String>,
    pub repaired: Option<String>,
}

impl ClaimSide {
    /// Its roles, in the order they come.
    pub fn crews(&self) -> impl Iterator<Item = usize> {
        [self.rescue, self.shuttles, self.tugs].into_iter().flatten()
    }
}

/// The ship, and who wants it.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimDef {
    /// The role of the ship (one craft).
    pub ship: usize,
    /// The sides, the one it belongs to first.
    pub sides: Vec<ClaimSide>,
    /// How many tugs together can move it: for any ship, and for certain classes.
    pub tugs: u32,
    pub tugs_for: Vec<(String, u32)>,
    /// Seconds until a side's first craft come, and after one kind is lost until the next.
    pub first: f32,
    pub next: f32,
    /// The share of their hit points the engines have when they run again.
    pub repair: f32,
    /// The behaviour that flies the repaired ship out, and the one that takes the recovery craft
    /// home when there is nothing left to do.
    pub flees: String,
    pub leaves: String,
    /// Seconds from the moment its owners give it up until it blows itself up.
    pub fuse: f32,
    /// The role of its escape pods, launched at that moment (`arrive: "false"`).
    pub pods: Option<usize>,
    /// The message then; `{name}`: the ship.
    pub abandoned: Option<String>,
}

impl ClaimDef {
    pub(super) fn parse(g: Get, roles: &[String]) -> Result<ClaimDef, String> {
        let role = |g: Get, key: &str| {
            let find = |name: &str| {
                let at = roles.iter().position(|r| r.eq_ignore_ascii_case(name));
                at.ok_or(format!("claim: {key}: unknown role '{name}'"))
            };
            g.str(key).map(find).transpose()
        };
        let line = |g: Get, key: &str| g.str(key).map(str::to_string);
        let side = |(faction, n): &(String, crate::formats::yaml::Node)| -> Result<ClaimSide, String> {
            let g = Get(n);
            Ok(ClaimSide {
                faction: faction.clone(),
                rescue: role(g, "rescue")?,
                shuttles: role(g, "shuttles")?,
                tugs: role(g, "tugs")?,
                grapplers: g.bool("grapplers").unwrap_or(false),
                first: g.qty("first", Unit::Time).map(|t| t.max(0.0)),
                taken: line(g, "taken"),
                repaired: line(g, "repaired"),
            })
        };
        let sides = g.node("sides").and_then(|n| n.as_map()).unwrap_or(&[]);
        let sides = sides.iter().map(side).collect::<Result<Vec<_>, _>>()?;
        if sides.is_empty() {
            return Err("claim: needs sides: (the one the ship belongs to first)".into());
        }
        let secs = |key: &str, or: f32| g.qty(key, Unit::Time).unwrap_or(or).max(0.0);
        let need = |key: &str| g.str(key).map(str::to_string).ok_or(format!("claim: needs {key}: (a behaviour)"));
        let per_class = g.map("tugs_for");
        let number = |(k, v): &(String, crate::formats::yaml::Node)| {
            Some((k.clone(), v.as_str()?.trim().parse::<f32>().ok()?.max(1.0) as u32))
        };
        Ok(ClaimDef {
            ship: role(g, "ship")?.ok_or("claim: needs ship: (a role)")?,
            sides,
            tugs: g.num("tugs").unwrap_or(2.0).max(1.0) as u32,
            tugs_for: per_class.iter().filter_map(number).collect(),
            first: secs("first", 30.0),
            next: secs("next", 15.0),
            repair: g.qty("repair", Unit::Fraction).unwrap_or(0.6).clamp(0.05, 1.0),
            flees: need("flees")?,
            leaves: need("leaves")?,
            fuse: secs("fuse", 60.0),
            pods: role(g, "pods")?,
            abandoned: line(g, "abandoned"),
        })
    }

    /// How many tugs a ship of `class` takes.
    pub fn tugs_to_move(&self, class: &str) -> u32 {
        self.tugs_for.iter().find(|(c, _)| c == class).map_or(self.tugs, |(_, n)| *n)
    }

    /// Its keys.
    pub fn schema() -> Vec<Field> {
        let side = vec![
            f("rescue", Ty::Name, "the role of a rescue ship: docking once it takes the ship over and repairs it"),
            f(
                "shuttles",
                Ty::Name,
                "the role of shuttles: the first to dock takes the ship over, the second repairs it",
            ),
            f("tugs", Ty::Name, "the role of tugs (do: tow), which drag the ship out if there are enough"),
            f("grapplers", Ty::Bool, "the grapplers the player has brought are tugs of this side too (no)"),
            f("first", Ty::Qty(Unit::Time), "how long after the start its first craft come (the first: below)"),
            f("taken", Ty::Text, "the message when the ship becomes theirs; {name}: the ship"),
            f("repaired", Ty::Text, "the message when they have its engines running; {name}: the ship"),
        ];
        vec![
            f("ship", Ty::Name, "the role of the ship, one craft; it is disabled from the start"),
            f(
                "sides",
                Ty::Dict(Box::new(Ty::Struct(side))),
                "who wants it, by faction, the one it belongs to first; their roles need arrive: \"false\" and come in turn: rescue, shuttles, tugs",
            ),
            f("tugs", Ty::Num, "how many tugs it takes to move the ship (2)"),
            f("tugs_for", Ty::Dict(Box::new(Ty::Num)), "the same for certain classes: {dominion_carrier: 3}"),
            f("first", Ty::Qty(Unit::Time), "how long after the start the first recovery craft come (30s)"),
            f("next", Ty::Qty(Unit::Time), "how long after one kind is lost the next comes (15s)"),
            f("repair", Ty::Qty(Unit::Fraction), "the share of their hit points its engines get back (60%)"),
            f("flees", Ty::Name, "the behaviour that flies the repaired ship out of the battle"),
            f("leaves", Ty::Name, "the behaviour that takes the recovery craft home when the race is over"),
            f("fuse", Ty::Qty(Unit::Time), "from the moment its owners give it up until it blows itself up (60s)"),
            f("pods", Ty::Name, "the role of its escape pods, launched at that moment"),
            f("abandoned", Ty::Text, "the message when they give it up; {name}: the ship"),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<ClaimDef, String> {
        let doc = crate::formats::yaml::parse(text).unwrap();
        let roles: Vec<String> = ["hulk", "crew", "boats", "pods"].map(String::from).to_vec();
        ClaimDef::parse(Get(&doc), &roles)
    }

    #[test]
    fn a_race_names_its_ship_and_its_sides_in_order() {
        let c = parse(
            "ship: hulk\nflees: run\nleaves: home\ntugs: 2\ntugs_for: {barge: 3}\npods: pods\nfuse: 90s\nsides:\n  them: {shuttles: boats, first: 5s}\n  us: {rescue: crew, grapplers: yes}\n",
        );
        let c = c.unwrap();
        assert_eq!((c.ship, c.pods, c.fuse, c.repair), (0, Some(3), 90.0, 0.6));
        assert_eq!((c.tugs_to_move("barge"), c.tugs_to_move("boat")), (3, 2));
        let sides: Vec<_> = c.sides.iter().map(|s| (s.faction.as_str(), s.crews().collect::<Vec<_>>())).collect();
        assert_eq!(sides, [("them", vec![2]), ("us", vec![1])], "the owner first");
        assert_eq!((c.sides[0].first, c.sides[1].first), (Some(5.0), None));
        assert!(c.sides[1].grapplers && !c.sides[0].grapplers);
    }

    #[test]
    fn what_is_missing_or_unknown_is_said() {
        let of = |text: &str| parse(text).unwrap_err();
        assert!(of("ship: hulk\nflees: run\nleaves: home\n").contains("sides"));
        assert!(of("flees: run\nleaves: home\nsides: {us: {rescue: crew}}\n").contains("ship"));
        assert!(of("ship: hulk\nleaves: home\nsides: {us: {rescue: crew}}\n").contains("flees"));
        assert!(of("ship: hulk\nflees: run\nleaves: home\nsides: {us: {rescue: nobody}}\n").contains("nobody"));
    }
}
