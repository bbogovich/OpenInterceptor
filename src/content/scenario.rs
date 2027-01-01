//! # Scenarios
//!
//! A scenario is a playable space arena described in a pack's `scenarios/*.yaml`. The
//! testbed's live test environments are scenarios, and Stage 3 missions build on the
//! same format. Being plain data, a modder can add a new test arena without writing Rust.
//!
//! ```yaml
//! id: flight-test
//! title: "Flight test: station patrol"
//! description: Fly around an X-COM base with two wingmen…
//! player: choose                # or a ship id
//! sun: [-0.4, 0.5, -0.8]        # direction *towards* the sun
//! starfield_seed: 7
//! objects:
//!   base:
//!     class: xcom_base
//!     position: [0, 0, -3000]   # metres; -z is "ahead" of the player's start
//!     rotation: [0, 0, 0]       # yaw, pitch, roll in degrees
//!     ai: idle                  # wingman | enemy | idle | target
//!   wing1: {class: lightning, ai: wingman, leader: player, offset: [-60, 0, 30]}
//!   wreck:
//!     class: wraith
//!     destroyed_systems: [engines, manoeuvring]   # start disabled (a capture target)
//!     protect: true                               # an objective: keep it alive
//!     hull: 40%
//!     behaviour: wraith_ambush  # fly this behaviour instead of the class's
//! nav:                          # optional navigation points (engine extension)
//!   alpha: {position: [0, 0, -3000]}
//! ```

use super::schema::{Get, Unit};
use crate::formats::yaml::Node;
use glam::Vec3;

/// How an object in a scenario is controlled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiRole {
    /// The human player (exactly one object, or `player = choose`).
    Player,
    /// Follows a leader in formation and attacks the leader's enemies.
    Wingman,
    /// Hunts hostile ships.
    Enemy,
    /// Holds position and does nothing (stations, parked ships).
    Idle,
    /// Flies a slow circle; a practice target that does not shoot back.
    Target,
}

impl AiRole {
    /// `enemy`, `wingman`, `target`, `idle` (or `player`).
    pub fn parse(s: &str) -> Option<AiRole> {
        Some(match s.to_ascii_lowercase().as_str() {
            "player" => AiRole::Player,
            "wingman" => AiRole::Wingman,
            "enemy" => AiRole::Enemy,
            "idle" => AiRole::Idle,
            "target" => AiRole::Target,
            _ => return None,
        })
    }
}

/// One object placed in a scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// The `<name>` from `[object.<name>]`.
    pub name: String,
    /// Ship class id (resolved against the ruleset when the scenario starts).
    pub class: String,
    pub faction: Option<String>,
    pub position: Vec3,
    /// Yaw, pitch, roll in degrees.
    pub rotation: Vec3,
    pub ai: AiRole,
    pub leader: Option<String>,
    pub offset: Vec3,
    /// Initial speed, m/s.
    pub speed: f32,
    /// Systems (kinds or system ids) that start destroyed.
    pub destroyed_systems: Vec<String>,
    /// Stopped by ordinary damage, not by disabling rays (`Ship::broken_down`).
    pub broken_down: bool,
    /// Starting hull as a fraction of the class's hit points.
    pub hull: f32,
    /// Mounted instead of the class's own modules: `(attachment point, class)`.
    pub modules: Option<Vec<(String, String)>>,
    /// An objective the player must keep alive (`protect: true`): marked on the HUD and
    /// skipped by "nearest enemy" for the player's side.
    pub protect: bool,
    /// What the mission turns on: the craft that comes for the cargo, the courier to stop
    /// (`priority: true`). The radar rings it.
    pub priority: bool,
    /// The model-set state to show it in (`state: build_25` — a station under
    /// construction); `None` = intact.
    pub state: Option<String>,
    /// A behaviour id overriding the class's (`behaviour = scout_saucer`).
    pub behaviour: Option<String>,
    /// The AI pilot's record (`pilot: {accuracy: 80, grade: 1, …}`); `None` = no record.
    pub pilot: Option<super::behaviour::PilotStats>,
    /// Whom it attacks or guards (`goal:`); a mission's roles give theirs to the whole
    /// group instead, so this is `None` there.
    pub goal: Option<GoalDef>,
}

/// What a craft or a group was sent to do (`goal: {attack: clippers, leash: 3km}` or
/// `goal: {guard: tugs}`): the names are roles in a mission, objects in a scenario.
/// How a pilot acts on it is in [`crate::sim::tactics`].
#[derive(Debug, Clone, PartialEq)]
pub struct GoalDef {
    /// Guard the named ships (`true`) or attack them.
    pub guard: bool,
    /// Attack them only until they are disabled (`take:`): somebody fetches them then.
    pub take: bool,
    /// Tugs: the role they bring what they take to (`to:`).
    pub to: Option<String>,
    /// `take:`: once this holds the ships are to be destroyed after all (a condition, as
    /// written; [`super::mission`] reads it).
    pub destroy_when: Option<String>,
    pub names: Vec<String>,
    /// Metres; `None` = the behaviour's `tactics:`.
    pub leash: Option<f32>,
    pub respond: Option<f32>,
    /// Guards: an enemy nearer to the guard than this comes first; beyond it, the one
    /// nearest to its charge (`near_me:`). `None` = always the one nearest to the guard.
    pub near_me: Option<f32>,
    /// Only some of an attacking group go for the goal (`chance:`, `attackers:`).
    pub share: Option<Share>,
    /// `at_least:` without `chance:` or `attackers:`: everyone is after the goal, and so many
    /// of them stay on it when the others turn on a defender.
    pub at_least: usize,
}

/// How much of a group a goal draws (`goal: {attack: base, chance: 75%, attackers: 3}`).
/// The others, and those past the limit, fight whoever is near, without a leash.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Share {
    /// The chance, 0..1, that a pilot choosing a target takes the goal.
    pub chance: f32,
    /// No more pilots than this go for it at a time; 0 = none does.
    pub attackers: usize,
    /// While fewer than this are on it, the next pilot to choose goes, without a roll.
    pub at_least: usize,
}

impl GoalDef {
    /// Reads `goal:` from a role or an object, if it has one.
    pub fn parse(g: Get) -> Result<Option<GoalDef>, String> {
        let Some(n) = g.node("goal").map(Get) else { return Ok(None) };
        let list = |k: &str| match n.str(k) {
            Some(one) => vec![one.to_ascii_lowercase()],
            None => n.list(k).iter().map(|x| x.to_ascii_lowercase()).collect(),
        };
        let (attack, ward, prize) = (list("attack"), list("guard"), list("take"));
        if [&attack, &ward, &prize].iter().filter(|l| !l.is_empty()).count() != 1 {
            return Err("goal: needs attack:, guard: or take: (one of them), naming whom".into());
        }
        let take = !prize.is_empty();
        let attack = if take { prize } else { attack };
        let destroy_when = n.str("destroy_when").map(str::to_string);
        if !take && (destroy_when.is_some() || n.str("to").is_some()) {
            return Err("goal: to: and destroy_when: go with take:".into());
        }
        let dist = |k: &str| n.qty(k, Unit::Distance).map(|v| v.max(0.0));
        let guard = attack.is_empty();
        // Either of the first two makes it a share; the one left out does not limit.
        let (chance, most, least) = (n.qty("chance", Unit::Fraction), n.num("attackers"), n.num("at_least"));
        let at_least = least.map_or(0, |v| v.max(0.0) as usize);
        let share = (chance.is_some() || most.is_some()).then(|| Share {
            chance: chance.unwrap_or(1.0).clamp(0.0, 1.0),
            attackers: most.map_or(usize::MAX, |v| v.max(0.0) as usize),
            at_least,
        });
        if guard && (share.is_some() || least.is_some()) {
            return Err("goal: chance:, attackers: and at_least: go with attack:, not guard:".into());
        }
        Ok(Some(GoalDef {
            guard,
            take,
            to: n.str("to").map(str::to_ascii_lowercase),
            destroy_when,
            names: if guard { ward } else { attack },
            leash: dist("leash"),
            respond: dist("respond"),
            near_me: dist("near_me"),
            share,
            at_least,
        }))
    }
}

/// Reads `personalities: {bold: 3, cautious: 1}`: behaviour ids and how often each is
/// picked (a weight of 0 never is, so a difficulty level can leave one out).
pub fn personalities(g: Get) -> Vec<(String, f32)> {
    g.map("personalities")
        .iter()
        .map(|(id, n)| (id.clone(), n.as_str().and_then(|v| v.trim().parse().ok()).unwrap_or(1.0f32).max(0.0)))
        .collect()
}

/// Picks one of `from` by weight, with `roll` in 0..1; `None` when all weights are 0.
pub fn pick<T>(from: &[(T, f32)], roll: f32) -> Option<&T> {
    let mut left = roll * from.iter().map(|(_, k)| k).sum::<f32>();
    from.iter().filter(|(_, k)| *k > 0.0).find_map(|(x, k)| {
        left -= k;
        (left < 0.0).then_some(x)
    })
}

/// A navigation point.
#[derive(Debug, Clone, PartialEq)]
pub struct NavPoint {
    pub name: String,
    pub position: Vec3,
}

/// A whole scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    pub description: String,
    /// `None` means the player picks a ship in the launcher.
    pub player_class: Option<String>,
    /// Where the player starts.
    pub player_position: Vec3,
    pub player_rotation: Vec3,
    /// How much of its hull the player's craft has left as the battle starts (1 = all).
    pub player_hull: f32,
    /// Instruments of the player's cockpit that are out of order at the start, and whether they
    /// are broken (`true`) or only fail.
    pub player_faults: Vec<(String, bool)>,
    pub sun_direction: Vec3,
    pub starfield_seed: u64,
    /// Asteroid fields, minefields, a black hole, an ion storm (`hazards:`; R-MSN-009).
    pub hazards: super::hazards::Hazards,
    /// The battle environment id (`environment:`; default open space; R-MSN-008).
    pub environment: Option<String>,
    /// Music asset reference.
    pub music: Option<String>,
    pub objects: Vec<Placement>,
    pub nav_points: Vec<NavPoint>,
    /// Index of the pack that defined it.
    pub pack: usize,
    /// Sort key in the launcher (lower first).
    pub order: i64,
}

fn vec3(g: Get, key: &str, default: Vec3) -> Vec3 {
    match g.nums(key) {
        Some(v) if v.len() == 3 => Vec3::new(v[0], v[1], v[2]),
        _ => default,
    }
}

impl Scenario {
    /// Parses scenario YAML text (`pack` is recorded for asset resolution).
    pub fn parse(text: &str, pack: usize) -> Result<Scenario, String> {
        let doc = crate::formats::yaml::parse(text).map_err(|e| format!("{}: {}", e.line, e.message))?;
        Scenario::from_yaml(&doc, pack)
    }

    /// Builds a scenario from a parsed file, checking it against the schema first. Errors
    /// read `<line>: <path>: <message>`.
    pub fn from_yaml(doc: &Node, pack: usize) -> Result<Scenario, String> {
        let mut problems = Vec::new();
        super::schema::validate(doc, &super::files::scenario(), "", &mut problems);
        if let Some(p) = problems.first() {
            return Err(format!("{}: {}: {}", p.line, p.path, p.message));
        }
        let g = Get(doc);
        let id = g.str("id").ok_or(format!("{}: a scenario needs an id", doc.line))?.to_string();
        let player = g.str("player").unwrap_or("choose");
        let mut objects = Vec::new();
        for (name, body) in g.map("objects") {
            let o = Get(body);
            let class = o.str("class").ok_or(format!("{}: objects.{name}: no class", body.line))?.to_string();
            let ai = match o.str("ai") {
                Some(a) => AiRole::parse(a).ok_or(format!("{}: objects.{name}: unknown ai '{a}'", body.line))?,
                None => AiRole::Idle,
            };
            objects.push(Placement {
                name: name.clone(),
                class,
                faction: o.str("faction").map(str::to_string),
                position: vec3(o, "position", Vec3::ZERO),
                rotation: vec3(o, "rotation", Vec3::ZERO),
                ai,
                leader: o.str("leader").map(str::to_string),
                offset: vec3(o, "offset", Vec3::new(-60.0, 0.0, 30.0)),
                speed: o.num("speed").unwrap_or(0.0),
                broken_down: o.bool("broken_down").unwrap_or(false),
                destroyed_systems: o.list("destroyed_systems").iter().map(|x| x.to_ascii_lowercase()).collect(),
                hull: o.qty("hull", Unit::Fraction).unwrap_or(1.0).clamp(0.01, 1.0),
                modules: None,
                protect: o.bool("protect").unwrap_or(false),
                priority: o.bool("priority").unwrap_or(false),
                state: o.str("state").map(str::to_ascii_lowercase),
                behaviour: o.str("behaviour").map(str::to_string),
                pilot: o.node("pilot").map(|n| super::behaviour::PilotStats::parse(Get(n))),
                goal: GoalDef::parse(o).map_err(|e| format!("objects.{name}: {e}"))?,
            });
        }
        let nav_points = g
            .map("nav")
            .iter()
            .map(|(name, body)| NavPoint { name: name.clone(), position: vec3(Get(body), "position", Vec3::ZERO) })
            .collect();
        Ok(Scenario {
            title: g.str("title").unwrap_or(&id).to_string(),
            description: g.str("description").unwrap_or("").trim().to_string(),
            player_class: (!player.eq_ignore_ascii_case("choose")).then(|| player.to_string()),
            player_position: vec3(g, "player_position", Vec3::ZERO),
            player_rotation: vec3(g, "player_rotation", Vec3::ZERO),
            player_hull: g.qty("player_hull", Unit::Fraction).unwrap_or(1.0).clamp(0.01, 1.0),
            player_faults: g
                .map("player_faults")
                .iter()
                .filter_map(|(k, v)| Some((k.to_ascii_lowercase(), v.as_str()? == "broken")))
                .collect(),
            sun_direction: vec3(g, "sun", Vec3::new(-0.4, 0.5, -0.8)).normalize_or(Vec3::Y),
            starfield_seed: g.num("starfield_seed").unwrap_or(1.0) as u64,
            environment: g.str("environment").map(str::to_string),
            hazards: match g.node("hazards") {
                Some(n) => {
                    let h = super::hazards::Hazards::parse(Get(n))?;
                    if h.around().next().is_some() {
                        return Err("hazards: around: needs a mission's roles; a scenario has none".into());
                    }
                    h
                }
                None => Default::default(),
            },
            music: g.str("music").map(str::to_string),
            order: g.num("order").unwrap_or(100.0) as i64,
            id,
            objects,
            nav_points,
            pack,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The goal of a one-object scenario whose `goal:` is `text`.
    fn goal(text: &str) -> Result<Option<GoalDef>, String> {
        let y = crate::formats::yaml::parse(&format!("goal: {text}\n")).map_err(|e| e.to_string())?;
        GoalDef::parse(Get(&y))
    }

    #[test]
    fn a_goal_may_draw_only_a_share() {
        let share = |t: &str| goal(t).unwrap().unwrap().share;
        assert_eq!(share("{attack: base}"), None);
        assert_eq!(
            share("{attack: base, chance: 75%, attackers: 3}"),
            Some(Share { chance: 0.75, attackers: 3, at_least: 0 })
        );
        // The key left out does not limit, and 0 is a limit of its own.
        assert_eq!(share("{attack: base, attackers: 0}"), Some(Share { chance: 1.0, attackers: 0, at_least: 0 }));
        assert_eq!(
            share("{attack: base, chance: 50%}"),
            Some(Share { chance: 0.5, attackers: usize::MAX, at_least: 0 })
        );
        assert_eq!(share("{attack: base, attackers: 2, at_least: 1}").map(|s| s.at_least), Some(1));
        assert_eq!(goal("{guard: base, near_me: 3500m}").unwrap().unwrap().near_me, Some(3500.0));
        assert!(goal("{guard: base, attackers: 2}").unwrap_err().contains("attack:"));
    }

    #[test]
    fn parses_objects_and_nav_points() {
        let s = Scenario::parse(
            "id: t\ntitle: Test\nplayer: lightning\nsun: [0, 1, 0]\norder: 5\nobjects:\n  base: {class: xcom_base, position: [0, 0, -3000]}\n  \
             w1: {class: lightning, ai: wingman, leader: player, offset: [10, 0, 5], speed: 100, destroyed_systems: [engines, vct], hull: 40%, protect: true}\n\
             nav:\n  alpha: {position: [1, 2, 3]}\n",
            2,
        )
        .unwrap();
        assert_eq!((s.id.as_str(), s.title.as_str(), s.pack, s.order), ("t", "Test", 2, 5));
        assert_eq!(s.player_class.as_deref(), Some("lightning"));
        assert_eq!(s.sun_direction, Vec3::Y);
        assert_eq!(s.objects.len(), 2);
        assert_eq!(s.objects[0].ai, AiRole::Idle, "default role");
        assert_eq!(s.objects[0].position, Vec3::new(0.0, 0.0, -3000.0));
        assert_eq!(s.objects[1].ai, AiRole::Wingman);
        assert_eq!(s.objects[1].leader.as_deref(), Some("player"));
        assert_eq!(s.objects[1].offset, Vec3::new(10.0, 0.0, 5.0));
        assert_eq!(s.objects[1].destroyed_systems, vec!["engines", "vct"]);
        assert!(s.objects[1].protect);
        assert_eq!((s.objects[0].hull, s.objects[1].hull), (1.0, 0.4));
        assert_eq!(s.nav_points[0].position, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn choose_means_the_launcher_picks() {
        let s = Scenario::parse("id: x\n", 0).unwrap();
        assert_eq!(s.player_class, None);
        assert_eq!(s.title, "x");
    }

    #[test]
    fn errors_name_the_line_and_path() {
        assert!(Scenario::parse("", 0).is_err());
        assert!(Scenario::parse("title: x\n", 0).is_err());
        for (text, needle) in [
            ("id: x\nobjects:\n  a: {class: c, ai: dance}\n", "objects.a.ai: 'dance' is not one of"),
            ("id: x\nobjects:\n  a: {}\n", "objects.a: no class"),
            ("id: x\nobjects:\n  a: {class: c, position: [1, 2]}\n", "objects.a.position: expected a list of 3"),
            ("id: x\nobjects:\n  a: {class: c, positon: [1, 2, 3]}\n", "did you mean 'position'"),
            ("id: x\nnav:\n  a: {position: 1}\n", "nav.a.position"),
        ] {
            let e = Scenario::parse(text, 0).unwrap_err();
            assert!(e.contains(needle), "{text}: {e}");
        }
    }
}
