//! # What a battle is worth (`debrief:`)
//!
//! After a battle the campaign makes up its account: so many saucers destroyed, a freighter
//! lost, two corpses brought home, each worth some points. The sum is the battle's score, and
//! together with the result it gives the rating, a word such as "good". Which things count,
//! what they are called and what they are worth is a pack's own, in the global section
//! `debrief:`; `campaign::debrief` does the counting.

use super::Item;
use crate::content::schema::{f, Field, Get, Ty};

/// One line the account can have.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Counted {
    pub id: String,
    /// Text or `@key` (resolved when the content is loaded).
    pub name: String,
    /// Index into [`DebriefDef::groups`].
    pub group: usize,
    /// What each is worth; `None`: what `scores:` gives the outcome it stands for.
    pub points: Option<f32>,
    /// What it counts, as the battle reports it: `destroyed(<class>)`, `captured(<class>)`,
    /// `lost(<class>)`, `saved(<class>)`, `score(<key>)`.
    pub on: Vec<String>,
}

/// Something that moves the rating by how many there were of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RatingCount {
    /// Ids of [`Counted`] lines, added up.
    pub of: Vec<String>,
    /// `[count, change]`, rising: the last one reached counts.
    pub steps: Vec<[f32; 2]>,
}

/// How a battle is rated: changes added up, then the first grade they are above.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rating {
    /// The change for a battle won, and for any other result.
    pub result: [f32; 2],
    /// The change for a score above 0, and for any other.
    pub score: [f32; 2],
    pub counts: Vec<RatingCount>,
    /// `(above, name)`, best first; the last one, without `above`, takes the rest.
    pub grades: Vec<(f32, String)>,
}

/// `debrief:`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DebriefDef {
    /// `(id, heading)`, in the order they are shown.
    pub groups: Vec<(String, String)>,
    pub rows: Vec<Counted>,
    /// The group outcomes with a `score(<key>)` and no line of their own are listed in.
    pub outcomes: usize,
    /// Goods brought home: their group, and points by item, else `item_points` each.
    pub item_group: usize,
    pub items: Vec<(String, f32)>,
    pub item_points: f32,
    pub rating: Option<Rating>,
    /// Said about people, `%s` being the pilot (and the second one the new rank).
    pub killed: String,
    pub injured: String,
    pub promoted: String,
}

impl DebriefDef {
    /// Parses the section; without one every battle is worth its outcomes' `score(…)`s.
    pub fn parse(g: Option<Get>, items: &[Item], errors: &mut Vec<String>) -> DebriefDef {
        let mut out = DebriefDef {
            groups: vec![("battle".into(), String::new())],
            killed: "%s was killed in action".into(),
            injured: "%s was wounded".into(),
            promoted: "%s was promoted to %s".into(),
            ..Default::default()
        };
        let Some(g) = g else { return out };
        // `points: s3` is the value under that key in the section itself: with `inherit:
        // original:<file>/<section>` the points come from the player's own files.
        let mut points = |text: Option<&str>, at: &str| -> Option<f32> {
            let t = text?.trim();
            let v = t.parse().ok().or_else(|| g.num(t));
            if v.is_none() {
                errors.push(format!("debrief: {at}: points: '{t}' is neither a number nor a key of the section"));
            }
            v
        };
        if !g.map("groups").is_empty() {
            out.groups =
                g.map("groups").iter().map(|(k, n)| (k.clone(), n.as_str().unwrap_or(k).to_string())).collect();
        }
        let mut wrong = Vec::new();
        let groups = out.groups.clone();
        let mut group = |name: Option<&str>, at: &str| match name {
            None => 0,
            Some(n) => groups.iter().position(|(id, _)| id == n).unwrap_or_else(|| {
                wrong.push(format!("debrief: {at}: no group '{n}'"));
                0
            }),
        };
        for (id, n) in g.map("rows") {
            let r = Get(n);
            out.rows.push(Counted {
                id: id.clone(),
                name: r.str("name").unwrap_or(id).to_string(),
                group: group(r.str("group"), id),
                points: points(r.str("points"), id),
                on: r.list("on"),
            });
        }
        out.outcomes = group(g.str("outcomes"), "outcomes");
        if let Some(i) = g.node("items").map(Get) {
            out.item_group = group(i.str("group"), "items");
            out.item_points = points(i.str("each"), "items").unwrap_or(0.0);
            for (item, n) in i.map("points") {
                out.items.push((item.clone(), points(n.as_str(), item).unwrap_or(0.0)));
            }
        }
        errors.append(&mut wrong);
        for (item, _) in out.items.iter().filter(|(i, _)| !items.iter().any(|x| &x.id == i)) {
            errors.push(format!("debrief: items: no item '{item}'"));
        }
        out.rating = g.node("rating").map(Get).map(|r| rating(r, &out.rows, errors));
        for (key, to) in [("killed", &mut out.killed), ("injured", &mut out.injured), ("promoted", &mut out.promoted)] {
            if let Some(t) = g.str(key) {
                *to = t.to_string();
            }
        }
        out
    }

    /// Every text a player reads, for `@key`s to be replaced.
    pub fn texts_mut(&mut self) -> impl Iterator<Item = &mut String> {
        let grades = self.rating.iter_mut().flat_map(|r| r.grades.iter_mut().map(|(_, t)| t));
        self.groups.iter_mut().map(|(_, t)| t).chain(self.rows.iter_mut().map(|r| &mut r.name)).chain(grades).chain([
            &mut self.killed,
            &mut self.injured,
            &mut self.promoted,
        ])
    }
}

/// Parses `rating: {result: [won, not], score: [above 0, not], counts, grades}`.
fn rating(g: Get, rows: &[Counted], errors: &mut Vec<String>) -> Rating {
    let two = |key: &str| match g.nums(key).as_deref() {
        Some([a, b]) => [*a, *b],
        _ => [0.0, 0.0],
    };
    let list = |key: &str| g.node(key).and_then(|n| n.as_seq()).unwrap_or(&[]);
    let mut counts = Vec::new();
    for n in list("counts") {
        let c = Get(n);
        let steps = c.node("steps").and_then(|n| n.as_seq()).unwrap_or(&[]);
        let steps: Vec<[f32; 2]> = steps
            .iter()
            .filter_map(|s| match s.as_seq()? {
                [a, b] => Some([a.as_str()?.parse().ok()?, b.as_str()?.parse().ok()?]),
                _ => None,
            })
            .collect();
        let of = c.list("of");
        for id in of.iter().filter(|id| !rows.iter().any(|r| &r.id == *id)) {
            errors.push(format!("debrief: rating: counts: no row '{id}'"));
        }
        if steps.is_empty() || steps.windows(2).any(|w| w[1][0] <= w[0][0]) {
            errors.push("debrief: rating: counts: steps must be [count, change] pairs, rising".into());
        }
        counts.push(RatingCount { of, steps });
    }
    let grades: Vec<(f32, String)> = list("grades")
        .iter()
        .map(|n| (Get(n).num("above").unwrap_or(f32::NEG_INFINITY), Get(n).str("name").unwrap_or_default().to_string()))
        .collect();
    if grades.is_empty() || grades.windows(2).any(|w| w[1].0 >= w[0].0) {
        errors.push("debrief: rating: grades must fall, the last one without 'above'".into());
    }
    Rating { result: two("result"), score: two("score"), counts, grades }
}

/// The keys of `debrief:`.
pub(super) fn schema() -> Vec<Field> {
    vec![
        f("inherit", Ty::Text, "original:<file>/<section>: rows may name that section's keys as their points"),
        f("groups", Ty::Dict(Box::new(Ty::Text)), "the table's headings in order, id: text or @key"),
        f(
            "rows",
            Ty::Dict(Box::new(Ty::Struct(vec![
                f("name", Ty::Text, "text or @key"),
                f("group", Ty::Name, "the heading it is under (the first)"),
                f("points", Ty::Text, "what each is worth: a number or a key of the inherited section (default: what scores: gives the outcome)"),
                f("on", Ty::List(Box::new(Ty::Text)), "what it counts: destroyed(<class>), captured(<class>), lost(<class>), saved(<class>) (protected and still there after a win), score(<key>)"),
            ]))),
            "what counts in a battle",
        ),
        f("outcomes", Ty::Name, "the group of score(<key>) outcomes without a row (the first)"),
        f(
            "items",
            Ty::Struct(vec![
                f("group", Ty::Name, "their heading"),
                f("each", Ty::Text, "points of an item not listed (0)"),
                f("points", Ty::Dict(Box::new(Ty::Text)), "item: a number or a key of the inherited section"),
            ]),
            "goods brought home",
        ),
        f(
            "rating",
            Ty::Struct(vec![
                f("result", Ty::Numbers(2), "the change for a win and for anything else"),
                f("score", Ty::Numbers(2), "the change for a score above 0 and for any other"),
                f(
                    "counts",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("of", Ty::List(Box::new(Ty::Name)), "rows, added up"),
                        f("steps", Ty::List(Box::new(Ty::Numbers(2))), "[count, change], rising: the last one reached"),
                    ]))),
                    "changes by how many there were of something",
                ),
                f(
                    "grades",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("above", Ty::Num, "the sum must be more than this (the last grade: left out)"),
                        f("name", Ty::Text, "the word, text or @key"),
                    ]))),
                    "best first",
                ),
            ]),
            "how a battle is rated",
        ),
        f("killed", Ty::Text, "a pilot died: %s"),
        f("injured", Ty::Text, "a pilot was wounded: %s"),
        f("promoted", Ty::Text, "a pilot has a new rank: %s, %s"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn points_are_numbers_or_keys_of_the_section_and_mistakes_are_told() {
        let doc = yaml::parse(
            "{s3: 75, groups: {craft: Craft, goods: Goods}, rows: {orb: {name: Orb, points: s3, on: [destroyed(orb)]}, \
             tug: {points: -5}, bad: {points: s9, group: nowhere}}, items: {group: goods, each: 2, points: {gem: 9}}, \
             rating: {counts: [{of: [none], steps: [[1, 1], [0, 0]]}], grades: []}}",
        )
        .unwrap();
        let mut errors = Vec::new();
        let d = DebriefDef::parse(Some(Get(&doc)), &[], &mut errors);
        assert_eq!((d.rows[0].points, d.rows[1].points, d.rows[1].name.as_str()), (Some(75.0), Some(-5.0), "tug"));
        assert_eq!((d.item_group, d.item_points), (1, 2.0));
        for what in ["'s9'", "no group 'nowhere'", "no item 'gem'", "no row 'none'", "rising", "grades must fall"] {
            assert!(errors.iter().any(|e| e.contains(what)), "{what}: {errors:?}");
        }
        assert_eq!(errors.len(), 6, "{errors:?}");
    }

    #[test]
    fn without_a_section_there_is_one_group_and_no_rating() {
        let d = DebriefDef::parse(None, &[], &mut Vec::new());
        assert_eq!((d.groups.len(), d.rating), (1, None));
    }
}
