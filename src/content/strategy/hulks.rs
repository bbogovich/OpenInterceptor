//! # Capital ships left adrift (`hulks:`)
//!
//! A capital ship whose engines are shot out is still there when the battle is over. The campaign
//! then puts a contact where she lies, and the battle with that contact is the race for her
//! (a mission with `claim:`). This block names those contacts and missions: one entry for each
//! class of the enemy's ships that can be won, and one for the player's own.

use super::source::Source;
use super::{BaseType, Raid};
use crate::content::schema::{f, Field, Get, Ty, Unit};

/// The contact and the missions for one kind of ship adrift.
#[derive(Debug, Clone, PartialEq)]
pub struct HulkKind {
    /// The raid whose contact lies there (an index into `raids`). Its mission is the race as it is
    /// when nobody else comes, its `stays:` how long the ship lies there.
    pub raid: usize,
    /// The mission when the third party (`rival:`) wants her too, and when it comes to help.
    pub rivals: Option<String>,
    pub helped: Option<String>,
    /// What such a ship is for the player once she is won: a base type with a `capital:` block.
    pub joins: Option<usize>,
}

/// The `hulks:` block.
#[derive(Debug, Clone, PartialEq)]
pub struct HulksDef {
    /// The enemy's ships that can be won, by ship class.
    pub classes: Vec<(String, HulkKind)>,
    /// The player's own.
    pub own: Option<HulkKind>,
    /// The faction that may turn up besides, the standing from which it does so as a friend, and
    /// the chance that it does when it is none.
    pub rival: Option<String>,
    pub friend: f32,
    pub chance: f32,
    /// What the map says of an enemy's ship, and of an own one. `{ship}`, `{hull}` and `{days}`
    /// are filled in.
    pub text: String,
    pub own_text: String,
}

impl HulksDef {
    /// The entry for an enemy ship of `class`.
    pub fn class(&self, class: &str) -> Option<&HulkKind> {
        self.classes.iter().find(|(c, _)| c == class).map(|(_, k)| k)
    }

    /// Every mission the block names, with the key it stands under.
    pub fn missions(&self) -> impl Iterator<Item = (String, &String)> {
        let own = self.own.iter().map(|k| ("own".to_string(), k));
        let all = self.classes.iter().map(|(c, k)| (format!("classes.{c}"), k)).chain(own);
        all.flat_map(|(at, k)| {
            let named = [("rivals", &k.rivals), ("helped", &k.helped)];
            named.into_iter().filter_map(move |(key, m)| Some((format!("{at}.{key}"), m.as_ref()?)))
        })
    }
}

/// `hulks:`, if the campaign has it.
pub(super) fn parse(
    src: &Source,
    raids: &[Raid],
    base_types: &[BaseType],
    errors: &mut Vec<String>,
) -> Option<HulksDef> {
    let n = src.global("hulks")?;
    let g = Get(&n);
    let mut kind = |at: &str, k: Get| {
        let name = k.str("raid").unwrap_or_default();
        let raid = raids.iter().position(|r| r.id == name);
        if raid.is_none() {
            errors.push(format!("hulks.{at}.raid: no raid '{name}'"));
        }
        let joins = k.str("joins").and_then(|j| {
            let t = base_types.iter().position(|t| t.id == j && t.capital.is_some());
            if t.is_none() {
                errors.push(format!("hulks.{at}.joins: no base type '{j}' with a capital: block"));
            }
            t
        });
        let text = |key: &str| k.str(key).map(str::to_string);
        Some(HulkKind { raid: raid?, rivals: text("rivals"), helped: text("helped"), joins })
    };
    let entries = g.node("classes").and_then(|c| c.as_map()).unwrap_or(&[]);
    let classes =
        entries.iter().filter_map(|(c, k)| Some((c.to_string(), kind(&format!("classes.{c}"), Get(k))?))).collect();
    let own = g.node("own").and_then(|k| kind("own", Get(k)));
    let or = |key: &str, text: &str| g.str(key).unwrap_or(text).to_string();
    Some(HulksDef {
        classes,
        own,
        rival: g.str("rival").map(str::to_string),
        friend: g.num("friend").unwrap_or(60.0),
        chance: g.qty("chance", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
        text: or("text", "{ship} drifts here without engines, {hull} of the hull left."),
        own_text: or("own_text", "{ship} drifts here without engines, {hull} of the hull left."),
    })
}

/// Its keys.
pub(super) fn schema() -> Vec<Field> {
    let kind = |joins: bool| {
        let mut keys = vec![
            f("raid", Ty::Name, "the raid whose contact she is: its mission is the race for her (claim:), its stays: how long she lies there"),
            f("rivals", Ty::Name, "the mission when the rival wants her too"),
            f("helped", Ty::Name, "the mission when the rival comes as a friend"),
        ];
        if joins {
            keys.push(f(
                "joins",
                Ty::Name,
                "the base type (with capital:) she becomes once she is won; none: nobody can use her",
            ));
        }
        Ty::Struct(keys)
    };
    vec![
        f("classes", Ty::Dict(Box::new(kind(true))), "the enemy's ships that can be won, by ship class"),
        f("own", kind(false), "the player's own capital ships"),
        f("rival", Ty::Name, "a third faction that may come too"),
        f("friend", Ty::Num, "the standing with it from which it comes to help (60)"),
        f("chance", Ty::Qty(Unit::Fraction), "the chance that it comes for her itself when it is no friend (0%)"),
        f("text", Ty::Text, "what the map says of her; {ship}, {hull} and {days} are filled in"),
        f("own_text", Ty::Text, "the same for one of the player's own"),
    ]
}
