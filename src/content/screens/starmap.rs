//! What a screen's star map has besides its stars: the picture behind them, the lines about
//! the chosen object, and the ball that moves the view (`map: {backdrop, details}` and the
//! widget `{kind: pan}`).

use crate::content::schema::{f, Field, Get, Ty};

/// The picture behind the stars (`backdrop:`). It slides less than the stars do when the view
/// moves, so they seem to float in front of it (parallax).
#[derive(Debug, Clone, PartialEq)]
pub struct Backdrop {
    pub image: String,
    /// How far it slides, picture pixels, while the view goes from one edge of the galaxy to
    /// the other: one number for each zoom level (the last serves the rest).
    pub travel: Vec<f32>,
    /// Picture pixels for one pixel of the screen's design space.
    pub scale: f32,
}

impl Backdrop {
    pub(super) fn parse(g: Get) -> Result<Backdrop, String> {
        Ok(Backdrop {
            image: g.str("image").ok_or("backdrop: image is required")?.to_string(),
            travel: g.nums("travel").unwrap_or_default(),
            scale: g.num("scale").filter(|v| *v > 0.0).unwrap_or(1.0),
        })
    }

    /// The part of the picture to show, `[x, y, w, h]` in its pixels: `window` is the map's
    /// size (design pixels), `place` where the view is in the galaxy (0 to 1 each way) and
    /// `size` the picture's. It never leaves the picture.
    pub fn part(&self, window: [f32; 2], place: [f32; 2], size: [f32; 2], level: usize) -> [f32; 4] {
        let travel = self.travel.get(level).or(self.travel.last()).copied().unwrap_or(0.0);
        let one = |k: usize| {
            let w = (window[k] * self.scale).min(size[k]);
            // In the middle of the galaxy the picture's middle shows.
            let at = (size[k] - w) * 0.5 + (place[k].clamp(0.0, 1.0) - 0.5) * travel;
            (at.clamp(0.0, size[k] - w), w)
        };
        let ((x, w), (y, h)) = (one(0), one(1));
        [x, y, w, h]
    }

    pub(super) fn schema() -> Vec<Field> {
        vec![
            f("image", Ty::Asset, "the picture"),
            f(
                "travel",
                Ty::List(Box::new(Ty::Num)),
                "how far it slides across the galaxy, its own px, for each zoom level",
            ),
            f("scale", Ty::Num, "its px for one px of the design space (1)"),
        ]
    }
}

/// The lines about the chosen object on the map itself (`details:`).
#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub font: Option<String>,
    pub colour: [f32; 4],
    /// One letter of each line is this bright, and it runs along the line.
    pub bright: [f32; 4],
    /// The lines; `{object}`, `{class}` and `{owner}` are filled in.
    pub lines: Vec<String>,
    /// The words for them by kind of object ([`DETAIL_NAMES`]).
    pub names: Vec<(String, String)>,
    /// The box the lines stand in: in the middle of the map, `gap` px above its centre or
    /// below it, on the side away from the object.
    pub size: [f32; 2],
    pub gap: f32,
    pub line_height: f32,
    /// Where each line stands instead: its left edge, the foot of its letters and its width, in
    /// design pixels. For a plate beside the map; empty: over the map, as above.
    pub places: Vec<[f32; 3]>,
}

/// The words [`Details::names`] can set, with their defaults.
pub const DETAIL_NAMES: [(&str, &str); 26] = [
    ("star", "Star"),
    ("installation", "Installation"),
    ("base", "Base"),
    ("own", "Ours"),
    ("rival_installation", "Enemy installation"),
    ("rival_base", "Base"),
    ("rival_outpost", "Outpost"),
    ("rival", "The enemy"),
    ("squadron", "Squadron"),
    ("rival_squadron", "Enemy squadron"),
    ("strike_force", "Enemy strike force"),
    ("freighter", "Freighter"),
    ("survey", "Survey ship"),
    ("probe", "Probe"),
    ("ship", "Capital ship"),
    ("colony", "Colony ship"),
    ("settlers", "Settlers"),
    ("nobody", "Nobody"),
    ("building", "Under construction"),
    ("attacked", "Under attack"),
    ("disabled", "Disabled"),
    ("repairing", "Under repair"),
    ("depleted", "Depleted"),
    ("working", "Operational"),
    ("visitor", "Unknown craft"),
    ("unknown", "Unknown"),
];

/// The word for a kind of object when a pack sets none.
pub fn detail_default(kind: &str) -> &'static str {
    DETAIL_NAMES.iter().find(|(k, _)| *k == kind).map_or("", |(_, d)| *d)
}

/// How a map shows its stars and what stands at them (`objects:`). Without it, the original's
/// way: everything at a star on one point.
#[derive(Debug, Clone, PartialEq)]
pub struct MapLook {
    /// A star's radius when the whole map is shown, design pixels.
    pub star: f32,
    /// How far from its star each thing there stands, design pixels (0: on it).
    pub apart: f32,
    /// A facility's mark, from its middle to a corner, design pixels.
    pub mark: f32,
    /// A convoy's or freighter's mark, nose to tail, design pixels, in its operator's colour
    /// (0: a dot).
    pub ship: f32,
    /// Pictures for the marks, by facility type, by its role, `base` or `colony`: white, to be
    /// tinted with the state's colour. What has none keeps the plain mark.
    pub icons: Vec<(String, String)>,
    /// The zoom the map opens at, about the first base (1: the whole map).
    pub zoom: f32,
    /// Colour and strength laid over what no radar of the player's sees, and over what is too
    /// far from their bases for a new one (`base_reach`).
    pub unseen: [f32; 4],
    pub unreached: [f32; 4],
}

impl MapLook {
    pub(super) fn parse(g: Get) -> MapLook {
        let rgba = |k: &str| <[f32; 4]>::try_from(g.nums(k).unwrap_or_default()).unwrap_or([0.0; 4]);
        MapLook {
            star: g.num("star").unwrap_or(2.5).max(0.5),
            apart: g.num("apart").unwrap_or(0.0).max(0.0),
            mark: g.num("mark").unwrap_or(3.5).max(0.5),
            ship: g.num("ship").unwrap_or(0.0).max(0.0),
            icons: g.map("icons").iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect(),
            zoom: g.num("zoom").unwrap_or(1.0).clamp(0.5, 12.0),
            unseen: rgba("unseen"),
            unreached: rgba("unreached"),
        }
    }

    pub(super) fn schema() -> Vec<Field> {
        vec![
            f("star", Ty::Num, "a star's radius with the whole map shown, px (2.5)"),
            f("apart", Ty::Num, "how far from its star each facility, probe and squadron there stands, px, each to be chosen by itself (0: all on the star)"),
            f("mark", Ty::Num, "a facility's mark, from its middle to a corner, px (3.5)"),
            f("ship", Ty::Num, "a convoy's or freighter's mark, nose to tail, px, in its operator's colour (0: a dot)"),
            f("icons", Ty::Dict(Box::new(Ty::Asset)), "pictures for the marks, by facility type id, role (mining, manufacturing, research), base or colony: white, tinted with the state's colour, as wide as twice `mark`"),
            f("zoom", Ty::Num, "the zoom the map opens at, about the first base (1: the whole map)"),
            f("unseen", Ty::Numbers(4), "colour and strength over what no radar of the player's sees (none)"),
            f("unreached", Ty::Numbers(4), "the same over what is too far for a new base (none)"),
        ]
    }
}

impl Details {
    pub(super) fn parse(g: Get) -> Details {
        let rgb = |k: &str, d: [f32; 4]| match g.nums(k).as_deref() {
            Some([r, gg, b]) => [*r, *gg, *b, 1.0],
            _ => d,
        };
        let lines = g.list("lines");
        Details {
            font: g.str("font").map(str::to_string),
            colour: rgb("colour", [0.0, 200.0 / 255.0, 0.0, 1.0]),
            bright: rgb("bright", [0.0, 1.0, 0.0, 1.0]),
            lines: match lines.is_empty() {
                true => ["Object: {object}", "Class: {class}", "Owner: {owner}"].map(String::from).to_vec(),
                false => lines,
            },
            names: g.map("names").iter().filter_map(|(k, n)| Some((k.clone(), n.as_str()?.to_string()))).collect(),
            size: match g.nums("size").as_deref() {
                Some([w, h]) => [*w, *h],
                _ => [180.0, 44.0],
            },
            gap: g.num("gap").unwrap_or(30.0),
            line_height: g.num("line_height").unwrap_or(13.0),
            places: match g.node("places").and_then(|n| n.as_seq()) {
                Some(rows) => rows.iter().filter_map(|n| <[f32; 3]>::try_from(super::numbers(n)?).ok()).collect(),
                None => Vec::new(),
            },
        }
    }

    /// The word for a kind of object.
    pub fn name(&self, kind: &str) -> &str {
        let default = detail_default(kind);
        self.names.iter().find(|(k, _)| k == kind).map_or(default, |(_, v)| v)
    }

    pub(super) fn schema() -> Vec<Field> {
        vec![
            f("font", Ty::Name, "a sheet font of the skin"),
            f("colour", Ty::Numbers(3), "the text (0, 0.78, 0)"),
            f("bright", Ty::Numbers(3), "the letter that lights up along each line (0, 1, 0)"),
            f("lines", Ty::List(Box::new(Ty::Text)), "three lines, text or @key, with {object}, {class}, {owner}; a line without one gets its own at the end"),
            f(
                "names",
                Ty::Struct(DETAIL_NAMES.iter().map(|(k, d)| f(k, Ty::Text, d)).collect()),
                "the words for the kinds of object and their owners, text or @key",
            ),
            f("size", Ty::Numbers(2), "the box the lines stand in (180 x 44)"),
            f("gap", Ty::Num, "px between the map's middle and the box (30)"),
            f("line_height", Ty::Num, "px from line to line (13)"),
            f(
                "places",
                Ty::List(Box::new(Ty::Numbers(3))),
                "[left, foot, width] of each line in design pixels, for a plate beside the map (none: over the map, by size, gap and line_height)",
            ),
        ]
    }
}

/// The ball that moves the map's view (`{kind: pan, pan: {…}}`): pressed off its middle it
/// rolls that way, and the view with it, the faster the farther out.
#[derive(Debug, Clone, PartialEq)]
pub struct PanDef {
    /// The first of its pictures: at rest, then `count` − 1 rolled ones, clockwise from up.
    pub frames: String,
    pub count: u32,
    /// Design pixels a second, pressed at its rim.
    pub speed: f32,
    /// Where it can be pressed: this far around its centre.
    pub reach: f32,
    /// The right button on it lists the bases and squadrons to go to.
    pub finder: bool,
}

impl PanDef {
    pub(super) fn parse(g: Get) -> Result<PanDef, String> {
        Ok(PanDef {
            frames: g.str("frames").ok_or("pan: frames is required")?.to_string(),
            count: g.num("count").map_or(17, |v| v.max(1.0) as u32),
            speed: g.num("speed").unwrap_or(240.0).max(0.0),
            reach: g.num("reach").filter(|v| *v > 0.0).unwrap_or(32.0),
            finder: g.bool("finder").unwrap_or(false),
        })
    }

    /// For a press at `(dx, dy)` from the ball's centre: the picture, and how fast the view
    /// moves (design pixels a second). `None` off the ball.
    pub fn press(&self, dx: f32, dy: f32) -> Option<(usize, [f32; 2])> {
        let d = (dx * dx + dy * dy).sqrt();
        if d > self.reach {
            return None;
        }
        // Near its middle it does not roll.
        if d < self.reach * 0.12 || self.count < 2 {
            return Some((0, [0.0, 0.0]));
        }
        let turns = self.count as f32 - 1.0;
        // 0 = up, clockwise (y points down on the screen).
        let angle = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU);
        let k = (angle / std::f32::consts::TAU * turns).round() as usize % turns as usize;
        let v = self.speed / self.reach;
        Some((k + 1, [dx * v, dy * v]))
    }

    pub(super) fn schema() -> Vec<Field> {
        vec![
            f("frames", Ty::Asset, "the first picture (at rest); the rolled ones follow, clockwise from up"),
            f("count", Ty::Num, "how many pictures (17)"),
            f("speed", Ty::Num, "design px a second the view moves, pressed at the rim (240)"),
            f("reach", Ty::Num, "px around the centre where it can be pressed (32)"),
            f("finder", Ty::Bool, "a right click on it lists the bases and squadrons to go to (no)"),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backdrop_slides_by_its_travel_and_stays_in_the_picture() {
        let b = Backdrop { image: String::new(), travel: vec![200.0, 100.0], scale: 1.0 };
        let part = |p: f32, level| b.part([300.0, 300.0], [p, 0.5], [600.0, 600.0], level);
        assert_eq!(part(0.5, 0), [150.0, 150.0, 300.0, 300.0]);
        assert_eq!((part(0.0, 0)[0], part(1.0, 0)[0]), (50.0, 250.0));
        assert_eq!((part(0.0, 1)[0], part(0.0, 7)[0]), (100.0, 100.0), "the last level's travel serves the rest");
        // Past the galaxy's edge, or with too much travel, the picture still fills the map.
        let far = Backdrop { travel: vec![9000.0], ..b };
        assert_eq!(far.part([300.0, 300.0], [4.0, 0.0], [600.0, 600.0], 0), [300.0, 0.0, 300.0, 300.0]);
    }

    #[test]
    fn lines_about_the_chosen_object_can_stand_beside_the_map() {
        let parse = |t: &str| Details::parse(Get(&crate::formats::yaml::parse(t).unwrap()));
        assert_eq!(parse("places: [[17, 53, 134], [17, 74, 116]]").places, [[17.0, 53.0, 134.0], [17.0, 74.0, 116.0]]);
        assert!(parse("gap: 26").places.is_empty(), "over the map, as in the original");
    }

    #[test]
    fn the_ball_rolls_where_it_is_pressed() {
        let p = PanDef { frames: String::new(), count: 17, speed: 100.0, reach: 30.0, finder: false };
        assert_eq!(p.press(0.0, 0.0), Some((0, [0.0, 0.0])));
        assert_eq!(p.press(0.0, -30.0), Some((1, [0.0, -100.0])), "up is the first rolled picture");
        assert_eq!(p.press(30.0, 0.0).unwrap().0, 5, "a quarter round");
        assert_eq!(p.press(-1.0, -29.0).unwrap().0, 1, "just left of up is nearest to up");
        assert_eq!(p.press(40.0, 0.0), None);
    }
}
