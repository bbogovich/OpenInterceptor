//! # Missions: battles with roles, waves, objectives and outcomes
//!
//! A scenario (`scenarios/*.yaml`) places fixed objects; a **mission** describes a
//! battle by *roles* — groups of craft whose classes, counts and arrivals vary — and
//! says when it is won or lost and what happens then. Missions are a rules section, so
//! they live in any rules folder (by convention `missions/*.yaml`) and get everything the
//! rules pipeline offers: `inherit`, `variants` per difficulty and `{per_level: […]}`.
//!
//! ```yaml
//! missions:
//!   defend_station:
//!     name: "@mission.defend_station.name"
//!     briefing: "@mission.defend_station.brief"
//!     player: {class: choose}
//!     roles:
//!       station: {class: guard_station, ai: idle, protect: true, at: {distance: 1.5km}}
//!       attackers:
//!         class: [scout_saucer, raider_saucer]     # each member picks one at random
//!         count: {per_level: [[2, 3], [3, 4], [4, 6]]}
//!         at: {distance: 6km, from: station}
//!       late: {class: raider_saucer, count: 2, arrive: "time > 90s", at: {distance: 5km}}
//!     waves:
//!       - {role: attackers, when: "time > 2min and alive(station)", count: [2, 3]}
//!     objectives:
//!       win: destroyed_all(attackers) and destroyed_all(late)
//!       lose: destroyed(station) or not player_alive
//!     optional: {untouched: "hull(station) > 90%"}
//!     timer: {after: 10min, then: draw}
//!     outcomes:
//!       win: [score(station_defended), salvage, "relation(senate, +5)"]
//!       lose: [lose(station)]
//!     chatter:
//!       - {when: arrived(late), line: "@chat.more_saucers"}
//!     debrief: {win: "@debrief.defend.win", lose: "@debrief.defend.lose"}
//! ```
//!
//! Conditions use the battle context ([`crate::script::battle`]), where the mission's
//! role names are constants, so a misspelled role is a load-time error. Outcomes are
//! action lists ([`crate::script::action`]). The runtime is [`crate::mission`].
//!
//! An outcome may hand over to a Tier 2 script, `script(scripts/<file>.ois:<function>)`:
//! it is compiled here against this mission's battle context (its roles included) and
//! runs at the end of the battle, before the debrief, with the outcome's own actions.

use super::orders::Order;
use super::scenario::{personalities, AiRole, GoalDef};
use super::schema::{Get, Unit};
use crate::script::{self, action, Expr};
use glam::Vec3;

mod boarding;
mod claim;
mod jump;
mod object;
mod orders;
mod superweapon;
pub use boarding::BoardingDef;
pub use claim::{ClaimDef, ClaimSide};
pub use jump::{HomeDef, JumpDef};
pub use object::ObjectDef;
pub use orders::{orders_field, path_field, OrderDef, PathDef};
pub use superweapon::{HoldsOutDef, SuperweaponDef};

/// Where (and when) a role's craft enter the battle.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrival {
    /// Distance from the reference point, metres.
    pub distance: f32,
    /// Direction from the reference point: yaw and pitch in degrees (0, 0 = straight
    /// ahead of the player's start, −Z); `None` = random.
    pub bearing: Option<[f32; 2]>,
    /// The role it is placed relative to; `None` = the player's start.
    pub from: Option<usize>,
    /// Each member is placed by one member of `from`, in turn, instead of all by their middle.
    pub each: bool,
    /// How far apart the members spread, metres.
    pub spread: f32,
    /// Free space each member keeps, hull to hull, to every craft already there, metres.
    /// `None` = the bigger hull's radius, at least [`CLEARANCE`].
    pub clear: Option<f32>,
    /// The role out of whose ship's hangar it comes; then the rest does not matter.
    pub hangar: Option<usize>,
    /// `hangar` is the station whose hyperspace portal it comes out of (`portal:`).
    pub portal: bool,
    /// It is moored to this role's ship or station from the start (`docked:`), each member at a dock
    /// point of its own; then the rest does not matter.
    pub docked: Option<usize>,
    /// It comes by one of the battle's jump points (`jump_point: random`), where there are any.
    pub jump_point: Option<JumpWay>,
}

/// Which of a battle's jump points somebody comes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpWay {
    Random,
    /// Any but the one the player came by (that one, if there is no other).
    Other,
    /// The one nearest to the role `from:` names, else to the player's start.
    Nearest,
    /// The one the player came by.
    Entry,
    /// The mission's own (`jump_points:`) with this number, counted from 0.
    Own(usize),
}

/// The least free space between an arriving craft and one already there, metres.
pub const CLEARANCE: f32 = 25.0;

impl Default for Arrival {
    fn default() -> Self {
        Arrival {
            distance: 0.0,
            bearing: Some([0.0, 0.0]),
            from: None,
            each: false,
            spread: 120.0,
            clear: None,
            hangar: None,
            portal: false,
            docked: None,
            jump_point: None,
        }
    }
}

/// The unit vector of a bearing `[yaw, pitch]` in degrees: `[0, 0]` is straight ahead of the
/// player's start (−Z), a positive yaw turns left, a positive pitch climbs. The battle and the
/// mission editor's map both place things with this.
pub fn bearing_dir([yaw, pitch]: [f32; 2]) -> Vec3 {
    let turn = glam::Quat::from_euler(glam::EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0);
    turn * Vec3::NEG_Z
}

/// The bearing of a **unit** direction: the reverse of [`bearing_dir`].
///
/// It does not make `d` a unit vector itself. Doing that to one that already is can change its
/// last digit, and a battle is a chain of sums: craft that start turned by a millionth of a
/// degree more end up in another fight. Old missions must fly exactly as they did.
pub fn bearing_of(d: Vec3) -> [f32; 2] {
    // (`clamp`: rounding may leave y a hair outside the range `asin` takes.)
    [(-d.x).atan2(-d.z).to_degrees(), d.y.clamp(-1.0, 1.0).asin().to_degrees()]
}

/// One role: a group of craft.
#[derive(Debug, Clone, PartialEq)]
pub struct RoleDef {
    pub name: String,
    /// Class ids; each member picks one at random.
    pub classes: Vec<String>,
    /// How many: a random count in `min..=max`.
    pub count: (u32, u32),
    pub faction: Option<String>,
    pub ai: AiRole,
    pub behaviour: Option<String>,
    pub protect: bool,
    /// What the mission turns on: the craft that comes for the cargo, the courier to stop
    /// (`priority: true`). The radar rings it.
    pub priority: bool,
    /// Model-set state (a construction stage).
    pub state: Option<String>,
    pub hull: f32,
    /// Each member's own hull, where they differ (what is left of a band that has fought
    /// before). Set by the campaign, never by a file.
    pub hulls: Vec<f32>,
    /// What is mounted on its members' attachment points, `(point, class)`, instead of the
    /// class's own `modules`; `None`: the class's.
    pub modules: Option<Vec<(String, String)>>,
    /// A capital ship of the campaign flies this role: its base's index, and for each entry
    /// of `modules` the module of the base it stands for. Set by the campaign, never by a file.
    pub ship: Option<(usize, Vec<usize>)>,
    /// The ship's own name, instead of the role's name and a number.
    pub named: Option<String>,
    pub destroyed_systems: Vec<String>,
    /// Starting speed, m/s, along the craft's heading.
    pub speed: f32,
    /// Which way it faces when it arrives, yaw and pitch in degrees as in `at.bearing`; `None` =
    /// towards the player's start.
    pub heading: Option<[f32; 2]>,
    pub at: Arrival,
    /// Wingmen: the formation they fly in (`formations.<id>`; default `flight.formation`).
    pub formation: Option<String>,
    /// Escorts: the role whose newest member they fly in formation on (`escort: tugs`).
    pub escort: Option<String>,
    /// A disabled member blows itself up while this holds (`scuttle:`).
    pub scuttle: Option<Expr>,
    /// Its members take up another behaviour when a condition first holds (`change:`).
    pub change: Option<ChangeDef>,
    /// What its members are told to do, line by line (`orders:`); empty = as `behaviour:` and
    /// `goal:` say. With a `path:` and no `orders:` this is the one line "travel".
    pub orders: Vec<OrderDef>,
    /// Points they fly through (`path:`).
    pub path: Option<PathDef>,
    /// `goal: {take: …, destroy_when: …}`, read.
    pub destroy_when: Option<Expr>,
    /// Whom the group attacks or guards (`goal: {attack: clippers}`); names are roles.
    pub goal: Option<GoalDef>,
    /// The briefing says nothing of it (`surprise: yes`).
    pub surprise: bool,
    /// The role whose ship's hangar its members go back to (`home:`).
    pub home: Option<usize>,
    /// How well its members and their turrets shoot (`aim: 100%`); `None`: as their behaviours do.
    pub aim: Option<f32>,
    /// How the player inspects its members (`inspect: {range: 400m, time: 2s}`).
    pub inspect: Option<InspectDef>,
    /// It is one of the player's grapplers, and waits to be called ([`MissionDef::with_grapplers`]).
    pub grappler: bool,
    /// Its members stay in the fight, however often they are disabled (`flees: no`).
    pub stands: bool,
    /// Once disabled its members stay so (`stays_disabled:`): stopping them is the mission.
    pub stays_disabled: bool,
    /// The role whose members these keep running, one each (`powers: flak`): each stands
    /// `at.distance` from its own, and with it goes the power. The role comes earlier in the list.
    pub powers: Option<usize>,
    /// Its members are modules of this role's members, those of its classes (`part_of: station`).
    pub part_of: Option<usize>,
    /// Every member is destroyed once this holds (`falls:`).
    pub falls: Option<Expr>,
    /// While this holds the player's wingmen leave its members alone (`spare:`).
    pub spare: Option<Expr>,
    /// They count for another faction once a condition holds (`turns: {when, faction}`).
    pub turns: Option<(Expr, String)>,
    /// When its members give up (`yields: {hull: 50%}`).
    pub yields: Option<YieldDef>,
    /// At whom, and from when, its members use their class's superweapon (`superweapon:`).
    pub superweapon: Option<SuperweaponDef>,
    /// No shot destroys them for now (`holds_out: {hull: 25%, while: …}`).
    pub holds_out: Option<HoldsOutDef>,
    /// They arrive as one flight, in formation until the enemy is near (`flight: true`).
    pub flight: bool,
    /// Behaviours its pilots are drawn from (`personalities: {bold: 3, cautious: 1}`);
    /// empty = the class's.
    pub personalities: Vec<(String, f32)>,
    /// `classes` lists the members one by one, instead of what each may be
    /// ([`MissionDef::settled`]).
    pub settled: bool,
    /// Its members come in these very classes: the story names the craft, or they are what is
    /// left of a band that has fought before (`as_written: yes`; [`super::escalation`]).
    pub as_written: bool,
    /// Its members take the classes of its list one after the other, from the first again when
    /// there are more members than classes, instead of by lot (`in_turn: yes`).
    pub in_turn: bool,
    /// When it arrives: `None` = at the start.
    pub arrive: Option<Expr>,
    /// The least and the most seconds after that it really does (`delay:`).
    pub delay: (f32, f32),
}

impl RoleDef {
    /// A role of one AI craft with nothing particular about it, for roles made in code.
    fn empty() -> RoleDef {
        RoleDef {
            name: String::new(),
            classes: Vec::new(),
            count: (1, 1),
            faction: None,
            ai: AiRole::Enemy,
            behaviour: None,
            protect: false,
            priority: false,
            state: None,
            hull: 1.0,
            hulls: Vec::new(),
            modules: None,
            ship: None,
            named: None,
            destroyed_systems: Vec::new(),
            speed: 0.0,
            heading: None,
            at: Arrival::default(),
            formation: None,
            escort: None,
            scuttle: None,
            change: None,
            orders: Vec::new(),
            path: None,
            destroy_when: None,
            goal: None,
            surprise: false,
            home: None,
            aim: None,
            inspect: None,
            grappler: false,
            stands: false,
            stays_disabled: false,
            powers: None,
            part_of: None,
            falls: None,
            spare: None,
            turns: None,
            yields: None,
            superweapon: None,
            holds_out: None,
            flight: false,
            personalities: Vec::new(),
            settled: false,
            as_written: false,
            in_turn: false,
            arrive: None,
            delay: (0.0, 0.0),
        }
    }
}

/// A capital ship of the campaign as a battle needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct ShipInBattle {
    /// Its index in the campaign's list of bases.
    pub base: usize,
    pub name: String,
    /// Its ship class.
    pub class: String,
    /// `(attachment point, class of the module there, index of the module in its base)`.
    pub modules: Vec<(String, String, usize)>,
    /// Hull it has left, as a fraction.
    pub hull: f32,
    /// Whose colours it flies, when not its class's own.
    pub faction: Option<String>,
    /// It has the modules of its class, and `modules` says nothing.
    pub as_built: bool,
}

/// What it takes to inspect a craft: stay within `range` metres of it for `time` seconds, with
/// it as the target unless it has to be `disabled` (X-Wing's cargo inspections). Conditions ask `inspected(role)`.
#[derive(Debug, Clone, PartialEq)]
pub struct InspectDef {
    pub range: f32,
    pub time: f32,
    /// Shown when a member has been inspected; `{name}` is the craft's name.
    pub line: String,
    /// Only a disabled craft can be inspected: it has to be stopped first.
    pub disabled: bool,
}

/// A craft that gives up instead of fighting to the end: below `hull` (a fraction of its
/// full hull) it is disabled for good, so any gun can stop it for an `inspect:`.
#[derive(Debug, Clone, PartialEq)]
pub struct YieldDef {
    pub hull: f32,
    /// Shown when a member gives up; `{name}` is the craft's name.
    pub line: String,
}

/// The name a goal uses for whichever craft the passenger is aboard (`goal: {take: passenger}`).
pub const PASSENGER: &str = "passenger";

/// The name a goal uses for the player's own craft (`goal: {attack: player}`). No role can have it.
pub const PLAYER: &str = "player";

/// `passenger:`: somebody aboard one craft of a role, whom both sides want
/// ([`crate::mission`], `passenger.rs`). Roles are indices.
#[derive(Debug, Clone, PartialEq)]
pub struct PassengerDef {
    /// The role one of whose craft they are on; the player finds out which with its `inspect:`.
    pub aboard: usize,
    /// The enemy craft that look for them (`seekers:`).
    pub seekers: Option<SeekersDef>,
    /// Both sides know from the start which craft it is.
    pub known: bool,
    /// They can only be taken off a craft that is disabled, also the first one.
    pub stopped: bool,
    /// The roles whose craft fetch them (`do: dock` behaviours).
    pub shuttles: Vec<usize>,
    /// Said when the player has found them, and when a shuttle has taken them over; `{name}`
    /// is the craft.
    pub found: String,
    pub taken: String,
}

/// Craft that find the passenger by staying near each craft for a while.
#[derive(Debug, Clone, PartialEq)]
pub struct SeekersDef {
    pub role: usize,
    /// Metres, and seconds in all near one craft.
    pub range: f32,
    pub time: f32,
    /// Said when they have found them; `{name}` is the craft.
    pub line: String,
}

impl PassengerDef {
    fn parse(g: Get, roles: &[String]) -> Result<PassengerDef, String> {
        let role = |key: &str, name: &str| {
            let at = roles.iter().position(|r| r.eq_ignore_ascii_case(name));
            at.ok_or(format!("passenger.{key}: unknown role '{name}'"))
        };
        let seekers = match g.node("seekers").map(Get) {
            None => None,
            Some(s) => Some(SeekersDef {
                role: role("seekers.role", s.str("role").unwrap_or(""))?,
                range: s.qty("range", Unit::Distance).unwrap_or(400.0),
                time: s.qty("time", Unit::Time).unwrap_or(8.0),
                line: s.str("line").unwrap_or("The enemy has found the passenger aboard {name}").to_string(),
            }),
        };
        Ok(PassengerDef {
            aboard: role("aboard", g.str("aboard").unwrap_or(""))?,
            seekers,
            known: g.bool("known").unwrap_or(false),
            stopped: g.bool("stopped").unwrap_or(false),
            shuttles: g.list("shuttles").iter().map(|r| role("shuttles", r)).collect::<Result<_, _>>()?,
            found: g.str("found").unwrap_or("The passenger is aboard {name}").to_string(),
            taken: g.str("taken").unwrap_or("{name} has the passenger aboard").to_string(),
        })
    }

    /// Its keys.
    pub fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        vec![
            f("aboard", Ty::Name, "the role: they are on one of its craft, drawn by lot, which inspect: tells"),
            f(
                "seekers",
                Ty::Struct(vec![
                    f("role", Ty::Name, "the enemy craft that look for them"),
                    f("range", Ty::Qty(Unit::Distance), "how near a craft they must be (400 m)"),
                    f("time", Ty::Qty(Unit::Time), "for how long, all in all (8 s)"),
                    f("line", Ty::Text, "the message when they have found them; {name}: the craft"),
                ]),
                "how the enemy finds them",
            ),
            f("known", Ty::Bool, "both sides know from the start which craft it is (no)"),
            f("stopped", Ty::Bool, "they can be taken off a craft only once it is disabled, also the first one (no)"),
            f("shuttles", Ty::List(Box::new(Ty::Name)), "the roles of either side that dock and take them away"),
            f("found", Ty::Text, "the message when the player has found them; {name}: the craft"),
            f("taken", Ty::Text, "the message when a shuttle has them aboard; {name}: the shuttle"),
        ]
    }
}

/// `delay: 20s` or `delay: [10s, 40s]`, in seconds.
fn seconds(g: Get, key: &str) -> (f32, f32) {
    let lo_hi = g.list(key);
    let one = |t: &String| super::schema::quantity(t, Unit::Time).unwrap_or(0.0).max(0.0);
    match lo_hi.as_slice() {
        [lo, hi] => (one(lo).min(one(hi)), one(hi).max(one(lo))),
        _ => {
            let t = g.qty(key, Unit::Time).unwrap_or(0.0).max(0.0);
            (t, t)
        }
    }
}

/// A role's new errand (`change:`): from when, and what its members do then.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeDef {
    pub when: Expr,
    /// Another behaviour (`None`: the one they have).
    pub behaviour: Option<String>,
    /// Another goal (`None`: with a new behaviour none at all, else the one they have).
    pub goal: Option<GoalDef>,
}

/// More craft of a role, when a condition first holds.
#[derive(Debug, Clone, PartialEq)]
pub struct WaveDef {
    pub role: usize,
    pub when: Expr,
    /// While it is due: once this no longer holds it is called off, and may be due again (`still:`).
    pub still: Option<Expr>,
    /// Overrides the role's count.
    pub count: Option<(u32, u32)>,
    /// Overrides the role's arrival.
    pub at: Option<Arrival>,
    /// Comes again this many seconds after it last came, while `when` still holds
    /// (`every: 90s`; `None` = once).
    pub every: Option<f32>,
    /// The least and the most seconds between `when` first holding and its coming (`after:`).
    pub after: (f32, f32),
    /// How many times it comes at most (`times:`).
    pub times: u32,
    /// What those who come with this wave are told to do; empty = as the role's.
    pub orders: Vec<OrderDef>,
    /// The points they fly through instead of the role's.
    pub path: Option<PathDef>,
}

/// The classes of objectives beside the primary ones (`objectives:`), which decide the battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// Not needed to win; it may be rewarded.
    Secondary,
    /// What the intelligence service is after: it opens research nobody needs to go on.
    Tertiary,
}

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Tier::Secondary => "Secondary",
            Tier::Tertiary => "Intelligence",
        }
    }
}

/// An objective that does not decide the battle.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskDef {
    pub id: String,
    pub tier: Tier,
    /// What has to be reached, once.
    pub when: Option<Expr>,
    /// What has to be so at the end of a battle that was won (`keep:`).
    pub keep: Option<Expr>,
    /// Counted instead of met or missed (`each:`): how many times it was done when the battle
    /// ends, however it ends. Its reward is paid that many times.
    pub each: Option<Expr>,
    /// Of how many, for the debriefing (`of:`).
    pub of: Option<Expr>,
    /// What the briefing and the debriefing call it.
    pub text: String,
    /// The briefing says nothing of it, and neither does the debriefing until it is met.
    pub hidden: bool,
    /// Done for the player when it is met.
    pub reward: Vec<action::Action>,
    /// The role it is about: a campaign that sends none of it drops the objective.
    pub about: Option<usize>,
}

impl TaskDef {
    fn parse(
        id: &str,
        tier: Tier,
        node: &crate::formats::yaml::Node,
        cond: &dyn Fn(&str, &str) -> Result<Expr, String>,
        number: &dyn Fn(&str, &str) -> Result<Expr, String>,
        hooks: &action::Hooks,
        roles: &[String],
    ) -> Result<TaskDef, String> {
        let g = Get(node);
        // `id: <condition>` for short.
        let when = node.as_str().or(g.str("when")).map(|t| cond(t, "when")).transpose()?;
        let keep = g.str("keep").map(|t| cond(t, "keep")).transpose()?;
        let each = g.str("each").map(|t| number(t, "each")).transpose()?;
        let of = g.str("of").map(|t| number(t, "of")).transpose()?;
        if when.is_none() && keep.is_none() && each.is_none() {
            return Err("needs when: or keep: (a condition), or each: (a number)".into());
        }
        if each.is_some() && (when.is_some() || keep.is_some()) {
            return Err("each: counts by itself; leave out when: and keep:".into());
        }
        let mut reward = Vec::new();
        for text in g.list("reward") {
            reward.push(
                action::parse_with(&text, action::MISSION_ACTIONS, Some(hooks)).map_err(|e| format!("reward: {e}"))?,
            );
        }
        Ok(TaskDef {
            id: id.to_string(),
            tier,
            when,
            keep,
            each,
            of,
            text: g.str("text").map_or_else(|| id.replace('_', " "), str::to_string),
            hidden: g.bool("hidden").unwrap_or(false),
            reward,
            about: g
                .str("about")
                .map(|r| {
                    let at = roles.iter().position(|x| x.eq_ignore_ascii_case(r));
                    at.ok_or(format!("about: unknown role '{r}'"))
                })
                .transpose()?,
        })
    }
}

/// `secondary:` and `tertiary:`.
pub fn tasks_schema() -> crate::content::schema::Ty {
    use crate::content::schema::{f, Ty};
    let full = Ty::Struct(vec![
        f("when", Ty::Condition, "met once this has held"),
        f("keep", Ty::Condition, "met if this holds when the battle has been won"),
        f("each", Ty::Text, "instead: a number, asked when the battle ends, however it ends: escaped(shuttles); the reward is given that many times"),
        f("of", Ty::Text, "with each: of how many, for the debriefing: members(shuttles)"),
        f("text", Ty::Text, "what the briefing calls it (a @key)"),
        f("hidden", Ty::Bool, "not told in the briefing (no)"),
        f("about", Ty::Name, "the role it is about; dropped when a campaign sends none of that role"),
        f("reward", Ty::List(Box::new(Ty::Text)), "actions, as in outcomes: (money(50000), page(x), one_of(…) …)"),
    ]);
    Ty::Dict(Box::new(Ty::Either(Box::new(Ty::Condition), Box::new(full))))
}

/// A radio line, said once when its condition first holds.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatterDef {
    pub when: Expr,
    /// Seconds `when` must have held without a break before the line is said (`after:`).
    pub after: f32,
    pub line: String,
    /// A radio clip spoken with the line (`voice:`; an asset in the mission's pack).
    pub voice: Option<String>,
    /// Its index in [`super::rules::Ruleset::voice_clips`], filled in by the rules.
    pub voice_clip: Option<u32>,
    /// Who says it: a voice set (`speaker:`), whose name and face the cockpit's display shows.
    pub speaker: Option<String>,
    /// That set's index in [`super::rules::Ruleset::voices`], filled in by the rules.
    pub speaker_set: Option<usize>,
}

/// A mission type.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MissionDef {
    pub id: String,
    /// The same mission as its other `random:` choices make it, this one being the first. Empty
    /// for a mission without choices, and once one has been picked ([`MissionDef::pick`]).
    pub others: Vec<MissionDef>,
    /// How likely it is among them.
    pub weight: f32,
    pub name: String,
    /// Its briefing; `{system}`, `{base}`, `{enemy}` … stand for names
    /// ([`MissionDef::brief`]).
    pub briefing: String,
    /// What the `%s`s of an original briefing text name, in order
    /// (`briefing_names: [system, corporation]`).
    pub briefing_names: Vec<String>,
    /// The player's ship class; `None` = chosen in the launcher.
    pub player_class: Option<String>,
    pub player_position: Vec3,
    /// The player is taken by surprise: it does not come out of a jump point (`ambushed:`).
    pub ambushed: bool,
    /// Further ways out of the battle (`jump_points:`, see `sim::jump`).
    pub jump_points: Vec<Arrival>,
    pub roles: Vec<RoleDef>,
    pub waves: Vec<WaveDef>,
    pub win: Option<Expr>,
    pub lose: Option<Expr>,
    pub draw: Option<Expr>,
    /// Optional objectives: `(id, condition)`, reported on the debrief.
    pub optional: Vec<(String, Expr)>,
    /// The primary objective in a few words, for the briefing (`orders:`).
    pub orders: String,
    /// Secondary and tertiary objectives.
    pub tasks: Vec<TaskDef>,
    /// `(seconds, result)`: the battle ends with `result` when the time runs out.
    pub timer: Option<(f32, String)>,
    /// The hyperdrive works at a jump point only, to the very end: also once the battle is
    /// decided and nobody is left (`jump_only:`), because more of them are on the way.
    pub jump_only: bool,
    /// Every disabled enemy comes home after a win, however few could fetch them: the battle is
    /// at a base's own door (`recovers_all:`).
    pub recovers_all: bool,
    /// `(result, actions)`; results are win, lose, draw, retreat and killed.
    pub outcomes: Vec<(String, Vec<action::Action>)>,
    pub chatter: Vec<ChatterDef>,
    /// `(result, text)`.
    pub debrief: Vec<(String, String)>,
    /// `(result, condition, text)`: what is said instead when the condition holds at the end; the
    /// first that fits (`debrief_if:`).
    pub debrief_if: Vec<(String, Expr, String)>,
    /// What the `%s`s of each result's original text name, in order, as `briefing_names` do.
    pub debrief_names: Vec<(String, Vec<String>)>,
    /// The cutscenes around the battle (`cutscene:`): `before`, or a result, and the cutscene's id.
    pub cutscene: Vec<(String, String)>,
    /// The names of the battle being flown, `(system, Vega)`; not in the file: the campaign
    /// gives them.
    pub names: Vec<(String, String)>,
    pub starfield_seed: u64,
    /// Single things that are just there (`objects:`): an asteroid, a mine, a cargo pod.
    pub objects: Vec<ObjectDef>,
    /// Asteroid fields, minefields, a black hole, an ion storm (`hazards:`; R-MSN-009).
    pub hazards: super::hazards::Hazards,
    /// The battle environment id (`environment:`; default open space; R-MSN-008).
    pub environment: Option<String>,
    pub sun: Vec3,
    /// Sort key in the launcher.
    pub order: i64,
    pub pack: usize,
    /// The role whose cargo containers count for the campaign (`cargo: clippers`): the
    /// debrief reports the share still aboard.
    pub cargo: Option<usize>,
    /// The role that is the attacked ship's own fighters (`guards: rockets`): as many as it has.
    pub guards: Option<usize>,
    /// What the enemy carries off of the `cargo` role are people (`prisoners: true`): the
    /// campaign then has prisoners to rescue.
    pub prisoners: bool,
    /// In a campaign, a missile somebody of the squadron must carry to it, and what is said
    /// when nobody does (`needs: {missile: nova_bomb, text: …}`).
    pub needs: Option<(String, String)>,
    /// In a campaign, the base type of the capital ship that takes its first protected role
    /// (`flagship:`), if the player has one.
    pub flagship: Option<String>,
    /// Its second part (`jump:`).
    pub jump: Option<JumpDef>,
    /// Once this holds the battle is won, but it goes on until the player leaves.
    pub secured: Option<Expr>,
    /// With `secured`: the battle ends when this holds, and no sooner by itself (`over:`).
    pub over: Option<Expr>,
    /// Somebody aboard one of its craft (`passenger:`).
    pub passenger: Option<PassengerDef>,
    /// Ships that boarders can take over (`boarding:`).
    pub boarding: Option<BoardingDef>,
    /// A disabled big ship that several sides race for (`claim:`).
    pub claim: Option<ClaimDef>,
    /// Factions that are enemies in this battle, whatever they are elsewhere (`hostile:`).
    pub hostile: Vec<(String, String)>,
    /// Factions that leave each other alone in this battle (`friendly:`).
    pub friendly: Vec<(String, String)>,
}

/// Pairs of factions, `[[a, b], [c, d]]` (`hostile:` and `friendly:`).
fn pairs(g: Get, key: &str) -> Result<Vec<(String, String)>, String> {
    let Some(list) = g.node(key).and_then(|n| n.as_seq()) else { return Ok(Vec::new()) };
    let pair = |p: &crate::formats::yaml::Node| match p.as_seq().unwrap_or(&[]) {
        [a, b] => Ok((a.as_str().unwrap_or("").into(), b.as_str().unwrap_or("").into())),
        _ => Err(format!("{key}: pairs of factions, [[a, b]]")),
    };
    list.iter().map(pair).collect()
}

/// The results a mission can end with.
/// `killed` is set by the engine when the player's craft is destroyed; a mission may
/// give it its own debrief and outcomes, else it takes the `lose` outcomes.
pub const RESULTS: [&str; 5] = ["win", "lose", "draw", "retreat", "killed"];

/// The key of `cutscene:` for the one that plays ahead of the battle; the others are
/// [`RESULTS`].
pub const BEFORE: &str = "before";

fn vec3(g: Get, key: &str, default: Vec3) -> Vec3 {
    match g.nums(key) {
        Some(v) if v.len() == 3 => Vec3::new(v[0], v[1], v[2]),
        _ => default,
    }
}

/// `count: 3` or `count: [2, 4]`.
fn count(g: Get, key: &str) -> Option<(u32, u32)> {
    if let Some(v) = g.nums(key) {
        let lo = v.first().copied().unwrap_or(1.0).max(0.0) as u32;
        let hi = v.get(1).copied().map(|x| x.max(0.0) as u32).unwrap_or(lo);
        return Some((lo.min(hi), lo.max(hi)));
    }
    g.num(key).map(|n| (n.max(0.0) as u32, n.max(0.0) as u32))
}

fn arrival(g: Get, roles: &[String]) -> Result<Arrival, String> {
    let from = match g.str("from") {
        None | Some("player") => None,
        Some(r) => Some(roles.iter().position(|x| x == r).ok_or(format!("at.from: unknown role '{r}'"))?),
    };
    let each = g.bool("each").unwrap_or(false);
    if each && from.is_none() {
        return Err("at.each: needs from: with the role whose members they are placed by".into());
    }
    Ok(Arrival {
        distance: g.qty("distance", Unit::Distance).unwrap_or(0.0).max(0.0),
        bearing: match g.str("bearing") {
            Some("random") => None,
            _ => match g.nums("bearing") {
                Some(v) if v.len() == 2 => Some([v[0], v[1]]),
                _ => Some([0.0, 0.0]),
            },
        },
        from,
        each,
        spread: g.qty("spread", Unit::Distance).unwrap_or(120.0).max(0.0),
        clear: g.qty("clear", Unit::Distance).map(|c| c.max(0.0)),
        hangar: match (g.str("hangar"), g.str("portal")) {
            (Some(_), Some(_)) => return Err("at: hangar or portal, not both".into()),
            (Some(r), _) | (_, Some(r)) => {
                Some(roles.iter().position(|x| x == r).ok_or(format!("at.hangar or portal: unknown role '{r}'"))?)
            }
            _ => None,
        },
        portal: g.str("portal").is_some(),
        docked: match g.str("docked") {
            Some(r) => Some(roles.iter().position(|x| x == r).ok_or(format!("at.docked: unknown role '{r}'"))?),
            None => None,
        },
        jump_point: match g.str("jump_point") {
            None => None,
            Some("random") => Some(JumpWay::Random),
            Some("other") => Some(JumpWay::Other),
            Some("nearest") => Some(JumpWay::Nearest),
            Some("entry") => Some(JumpWay::Entry),
            // One of the mission's own, by its number.
            Some(x) => match x.parse::<usize>() {
                Ok(n) if n > 0 => Some(JumpWay::Own(n - 1)),
                _ => {
                    return Err(format!("at.jump_point: '{x}' is not random, other, nearest, entry or a number from 1"))
                }
            },
        },
    })
}

/// `text` with its `%s`s turned into `{name}`s, in order; one too many vanishes.
fn named(text: &str, names: &[String]) -> String {
    let mut names = names.iter();
    let mut parts = text.split("%s");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        if let Some(n) = names.next() {
            out += &format!("{{{n}}}");
        }
        out += part;
    }
    out
}

/// `text` with its `{name}`s filled in ([`MissionDef::brief`]).
fn fill_names(text: &str, name: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, (key, after))) = rest.split_once('{').and_then(|(b, a)| a.split_once('}').map(|x| (b, x))) {
        out += before;
        out += &name(key).unwrap_or_else(|| match key {
            "system" => "frontier".to_string(),
            "enemy" => "craft".to_string(),
            "base" | "corporation" | "raid" => format!("the {key}"),
            other => other.replace('_', " "),
        });
        rest = after;
    }
    out += rest;
    // A name may open the text.
    let mut c = out.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

impl MissionDef {
    /// Turns the `%s`s of an original briefing text into the names `briefing_names` gives
    /// them (`{system}` …), so that every briefing reads the same way afterwards.
    /// (The debriefs' too, by `debrief_names`.)
    pub fn name_briefing(&mut self) {
        self.briefing = named(&self.briefing, &self.briefing_names);
        for (result, text) in &mut self.debrief {
            let names = self.debrief_names.iter().find(|(r, _)| r == result);
            *text = named(text, names.map_or(&[], |(_, n)| n));
        }
    }

    /// What the mission says about its end (`debrief:`), with the battle's names; empty when
    /// it says nothing about `result`.
    pub fn closing_words(&self, result: &str) -> String {
        let said = self.debrief.iter().find(|(r, _)| r == result).map(|(_, text)| text.as_str());
        self.with_names(said.unwrap_or_default())
    }

    /// `text` with the battle's names in it.
    pub fn with_names(&self, text: &str) -> String {
        fill_names(text, &|key| self.names.iter().find(|(k, _)| k == key).map(|(_, name)| name.clone()))
    }

    /// The briefing with its names filled in: `name("system")` answers for `{system}`, and
    /// a name nobody knows (a mission flown outside a campaign) reads as plain words.
    pub fn brief(&self, name: &dyn Fn(&str) -> Option<String>) -> String {
        let mut text = fill_names(&self.briefing, name);
        let open = self.tasks.iter().filter(|t| !t.hidden).map(|t| (t.tier.name(), t.text.as_str()));
        let first = (!self.orders.is_empty()).then_some(("Primary", self.orders.as_str()));
        for (k, (tier, what)) in first.into_iter().chain(open).enumerate() {
            text += if k == 0 { "\n\n" } else { "\n" };
            text += &format!("{tier}: {what}");
        }
        text
    }

    /// Builds a mission from its resolved definition. `classes` are the known ship and
    /// object ids; `levels` the campaign's difficulty level names.
    pub fn parse(id: &str, g: Get, pack: usize, classes: &[String], levels: &[String]) -> Result<MissionDef, String> {
        Self::parse_with(id, g, pack, classes, levels, &crate::script::stmt::Library::default())
    }

    /// [`MissionDef::parse`] with the packs' script files, for `script(...)` outcomes.
    pub fn parse_with(
        id: &str,
        g: Get,
        pack: usize,
        classes: &[String],
        levels: &[String],
        scripts: &crate::script::stmt::Library,
    ) -> Result<MissionDef, String> {
        // Role names first: conditions refer to them.
        let role_nodes = g.map("roles");
        if role_nodes.is_empty() {
            return Err("a mission needs roles: {…}".into());
        }
        let role_names: Vec<String> = role_nodes.iter().map(|(k, _)| k.to_ascii_lowercase()).collect();
        if role_names.iter().any(|r| r == "player") {
            return Err("roles: 'player' is reserved (the player's craft)".into());
        }
        let schema = script::battle::schema(&role_names, levels);
        let cond = |text: &str, at: &str| script::parse_condition(text, &schema).map_err(|e| format!("{at}: {e}"));
        let mut roles = Vec::new();
        for (name, node) in role_nodes {
            let r = Get(node);
            let at = |m: String| format!("roles.{name}.{m}");
            let classes_of: Vec<String> = match r.node("class").and_then(|n| n.as_seq()) {
                Some(_) => r.list("class"),
                None => r.str("class").map(|c| vec![c.to_string()]).unwrap_or_default(),
            };
            if classes_of.is_empty() {
                return Err(at("class: needed (a class id or a list)".into()));
            }
            for c in &classes_of {
                if !classes.iter().any(|k| k.eq_ignore_ascii_case(c)) {
                    return Err(at(format!("class: unknown class '{c}'")));
                }
            }
            let ai = match r.str("ai") {
                Some(a) => AiRole::parse(a).ok_or(at(format!("ai: '{a}' is not enemy, wingman, target or idle")))?,
                None => AiRole::Enemy,
            };
            // A role that has to stand before this one. (`roles` holds the ones read so far.)
            let further_up = |key: &str| -> Result<Option<usize>, String> {
                let Some(p) = r.str(key) else { return Ok(None) };
                let there = role_names.iter().position(|x| x.eq_ignore_ascii_case(p));
                let there = there.ok_or(at(format!("{key}: unknown role '{p}'")))?;
                if there >= roles.len() {
                    return Err(at(format!("{key}: '{p}' must stand before it in roles:")));
                }
                Ok(Some(there))
            };
            let (powers, part_of) = (further_up("powers")?, further_up("part_of")?);
            roles.push(RoleDef {
                name: name.to_ascii_lowercase(),
                classes: classes_of,
                count: count(r, "count").unwrap_or((1, 1)),
                faction: r.str("faction").map(str::to_string),
                ai,
                behaviour: r.str("behaviour").map(str::to_string),
                protect: r.bool("protect").unwrap_or(false),
                priority: r.bool("priority").unwrap_or(false),
                state: r.str("state").map(str::to_ascii_lowercase),
                hull: r.qty("hull", Unit::Fraction).unwrap_or(1.0).clamp(0.01, 1.0),
                hulls: Vec::new(),
                modules: match r.node("modules") {
                    None => None,
                    Some(_) => {
                        let mut out = Vec::new();
                        for (slot, class) in r.map("modules") {
                            let class = class.as_str().unwrap_or("");
                            if !classes.iter().any(|k| k.eq_ignore_ascii_case(class)) {
                                return Err(at(format!("modules.{slot}: unknown class '{class}'")));
                            }
                            out.push((slot.to_ascii_lowercase(), class.to_string()));
                        }
                        Some(out)
                    }
                },
                ship: None,
                named: None,
                destroyed_systems: r.list("destroyed_systems"),
                speed: r.num("speed").unwrap_or(0.0),
                heading: r.nums("heading").filter(|v| v.len() == 2).map(|v| [v[0], v[1]]),
                at: match r.node("at") {
                    Some(n) => arrival(Get(n), &role_names).map_err(at)?,
                    None => Arrival::default(),
                },
                formation: r.str("formation").map(str::to_string),
                escort: r.str("escort").map(str::to_ascii_lowercase),
                scuttle: match r.str("scuttle") {
                    Some(t) => Some(cond(t, &at("scuttle".into()))?),
                    None => None,
                },
                change: match r.node("change").map(Get) {
                    Some(c) => {
                        let when = c.str("when").ok_or(at("change: needs when:".into()))?;
                        let goal = GoalDef::parse(c).map_err(|e| at(format!("change.{e}")))?;
                        let behaviour = c.str("behaviour").map(str::to_string);
                        if behaviour.is_none() && goal.is_none() {
                            return Err(at("change: needs behaviour: or goal:".into()));
                        }
                        Some(ChangeDef { when: cond(when, &at("change.when".into()))?, behaviour, goal })
                    }
                    None => None,
                },
                orders: match r.node("orders") {
                    Some(n) => orders::parse_list(n, &role_names, &cond).map_err(at)?,
                    None => Vec::new(),
                },
                path: r.node("path").map(PathDef::parse).transpose().map_err(at)?,
                spare: match r.str("spare") {
                    Some(t) => Some(cond(t, &at("spare".into()))?),
                    None => None,
                },
                turns: match r.node("turns").map(Get) {
                    Some(c) => {
                        let when = c.str("when").ok_or(at("turns: needs when:".into()))?;
                        let to = c.str("faction").ok_or(at("turns: needs faction:".into()))?;
                        Some((cond(when, &at("turns.when".into()))?, to.to_string()))
                    }
                    None => None,
                },
                destroy_when: match GoalDef::parse(r).ok().flatten().and_then(|g| g.destroy_when) {
                    Some(t) => Some(cond(&t, &at("goal.destroy_when".into()))?),
                    None => None,
                },
                goal: GoalDef::parse(r).map_err(at)?,
                home: match r.str("home") {
                    Some(h) => Some(
                        role_names
                            .iter()
                            .position(|x| x.eq_ignore_ascii_case(h))
                            .ok_or(at(format!("home: unknown role '{h}'")))?,
                    ),
                    None => None,
                },
                surprise: r.bool("surprise").unwrap_or(false),
                aim: r.qty("aim", Unit::Fraction).map(|a| a.clamp(0.0, 1.0)),
                inspect: r.node("inspect").map(|n| {
                    let g = Get(n);
                    InspectDef {
                        range: g.qty("range", Unit::Distance).unwrap_or(400.0),
                        time: g.qty("time", Unit::Time).unwrap_or(2.0),
                        line: g.str("line").unwrap_or("Inspected: {name}").to_string(),
                        disabled: g.bool("disabled").unwrap_or(false),
                    }
                }),
                grappler: false,
                stands: !r.bool("flees").unwrap_or(true),
                stays_disabled: r.bool("stays_disabled").unwrap_or(false),
                powers,
                part_of,
                falls: match r.str("falls") {
                    Some(t) => Some(cond(t, &at("falls".into()))?),
                    None => None,
                },
                yields: r.node("yields").map(|n| {
                    let g = Get(n);
                    YieldDef {
                        hull: g.qty("hull", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
                        line: g.str("line").unwrap_or("{name} has given up").to_string(),
                    }
                }),
                superweapon: match r.node("superweapon") {
                    Some(n) => Some(SuperweaponDef::parse(Get(n), &role_names, &cond).map_err(at)?),
                    None => None,
                },
                holds_out: match r.node("holds_out") {
                    Some(n) => Some(HoldsOutDef::parse(Get(n), &cond).map_err(at)?),
                    None => None,
                },
                flight: r.bool("flight").unwrap_or(false),
                personalities: personalities(r),
                settled: false,
                as_written: r.bool("as_written").unwrap_or(false),
                in_turn: r.bool("in_turn").unwrap_or(false),
                arrive: match r.str("arrive") {
                    Some(t) => Some(cond(t, &at("arrive".into()))?),
                    None => None,
                },
                delay: seconds(r, "delay"),
            });
        }
        // One generator for each of those it powers: the briefing then says the right number.
        for k in 0..roles.len() {
            if let Some(p) = roles[k].powers {
                roles[k].count = roles[p].count;
            }
            // Parts are where their ship is, and come when it does.
            if let Some(p) = roles[k].part_of {
                roles[k].at = Arrival { from: Some(p), distance: 0.0, ..Arrival::default() };
                (roles[k].arrive, roles[k].delay) = (roles[p].arrive.clone(), roles[p].delay);
            }
        }
        // `orders:` takes the place of `goal:`, `change:` and `escort:`; a `path:` alone is an
        // order to travel it.
        for (role, (_, node)) in roles.iter_mut().zip(role_nodes) {
            let at = |m: &str| format!("roles.{}.{m}", role.name);
            if role.path.is_some() && role.orders.is_empty() {
                if role.goal.is_some() || role.escort.is_some() {
                    return Err(at("path: with goal: or escort: write what they do as orders:"));
                }
                role.orders.push(orders::travel_only());
            }
            if role.orders.is_empty() {
                continue;
            }
            if let Some(key) = ["goal", "change", "escort"].iter().find(|k| node.get(k).is_some()) {
                return Err(at(&format!("orders: and {key}: together; write it as a line of orders:")));
            }
            if role.ai != AiRole::Enemy {
                return Err(at("orders: only for craft the computer flies (ai: enemy); wingmen take the player's"));
            }
        }
        let mut waves = Vec::new();
        for (k, w) in g.node("waves").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().enumerate() {
            let w = Get(w);
            let at = format!("waves[{k}]");
            let role = w.str("role").ok_or(format!("{at}: needs role:"))?;
            let role = role_names.iter().position(|r| r == role).ok_or(format!("{at}: unknown role '{role}'"))?;
            let mut wave_orders = match w.node("orders") {
                Some(n) => orders::parse_list(n, &role_names, &cond).map_err(|e| format!("{at}: {e}"))?,
                None => Vec::new(),
            };
            let path = w.node("path").map(PathDef::parse).transpose().map_err(|e| format!("{at}: {e}"))?;
            if path.is_some() && wave_orders.is_empty() {
                // (The role's own orders stay, and they fly this path if they travel.)
                if roles[role].orders.is_empty() {
                    wave_orders.push(orders::travel_only());
                }
            }
            if !wave_orders.is_empty() && roles[role].ai != AiRole::Enemy {
                return Err(format!("{at}: orders: only for craft the computer flies (ai: enemy)"));
            }
            waves.push(WaveDef {
                orders: wave_orders,
                path,
                role,
                when: cond(w.str("when").ok_or(format!("{at}: needs when:"))?, &at)?,
                still: w.str("still").map(|s| cond(s, &at)).transpose()?,
                count: count(w, "count"),
                at: match w.node("at") {
                    Some(n) => Some(arrival(Get(n), &role_names).map_err(|e| format!("{at}: {e}"))?),
                    None => None,
                },
                every: w.qty("every", Unit::Time).filter(|s| *s > 0.0),
                after: seconds(w, "after"),
                // (`as` cannot overflow here: a float that is too big becomes the biggest number.)
                times: match (w.num("times"), w.node("every")) {
                    (Some(n), _) => n.max(1.0) as u32,
                    (None, Some(_)) => u32::MAX,
                    (None, None) => 1,
                },
            });
        }
        let obj = g.node("objectives").map(Get);
        let objective = |k: &str| -> Result<Option<Expr>, String> {
            match obj.and_then(|o| o.str(k)) {
                Some(t) => cond(t, &format!("objectives.{k}")).map(Some),
                None => Ok(None),
            }
        };
        let (win, lose, draw) = (objective("win")?, objective("lose")?, objective("draw")?);
        let (secured, over) = (objective("secured")?, objective("over")?);
        if win.is_none() && secured.is_none() && lose.is_none() && g.node("timer").is_none() {
            return Err("objectives: a mission needs win, lose or a timer to end".into());
        }
        let mut optional = Vec::new();
        for (k, v) in g.map("optional") {
            let text = v.as_str().ok_or(format!("optional.{k}: needs a condition"))?;
            optional.push((k.clone(), cond(text, &format!("optional.{k}"))?));
        }
        let timer = match g.node("timer").map(Get) {
            Some(t) => {
                let after = t.qty("after", Unit::Time).ok_or("timer: needs after: (a time)")?;
                let then = t.str("then").unwrap_or("draw").to_string();
                if !RESULTS.contains(&then.as_str()) {
                    return Err(format!("timer.then: '{then}' is not win, lose, draw, retreat or killed"));
                }
                Some((after, then))
            }
            None => None,
        };
        let mut outcomes = Vec::new();
        let hooks = action::Hooks { library: scripts, schema: &schema, context: "battle" };
        for (result, list) in g.map("outcomes") {
            if !RESULTS.contains(&result.as_str()) {
                return Err(format!("outcomes.{result}: results are win, lose, draw, retreat and killed"));
            }
            let mut actions = Vec::new();
            for item in list.as_seq().unwrap_or(&[]) {
                let text = item.as_str().unwrap_or_default();
                actions.push(
                    action::parse_with(text, action::MISSION_ACTIONS, Some(&hooks))
                        .map_err(|e| format!("outcomes.{result}: {e}"))?,
                );
            }
            outcomes.push((result.clone(), actions));
        }
        let mut tasks = Vec::new();
        let number = |text: &str, at: &str| match script::parse(text, &schema) {
            Ok((e, script::Type::Num)) => Ok(e),
            Ok(_) => Err(format!("{at}: '{text}' is a condition, not a number")),
            Err(e) => Err(format!("{at}: {e}")),
        };
        for (tier, key) in [(Tier::Secondary, "secondary"), (Tier::Tertiary, "tertiary")] {
            for (id, node) in g.map(key) {
                let at = format!("{key}.{id}");
                tasks.push(
                    TaskDef::parse(id, tier, node, &cond, &number, &hooks, &role_names)
                        .map_err(|e| format!("{at}: {e}"))?,
                );
            }
        }
        let mut chatter = Vec::new();
        for (k, c) in g.node("chatter").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().enumerate() {
            let c = Get(c);
            let at = format!("chatter[{k}]");
            chatter.push(ChatterDef {
                when: cond(c.str("when").ok_or(format!("{at}: needs when:"))?, &at)?,
                after: c.qty("after", Unit::Time).unwrap_or(0.0).max(0.0),
                line: c.str("line").ok_or(format!("{at}: needs line:"))?.to_string(),
                voice: c.str("voice").map(str::to_string),
                voice_clip: None,
                speaker: c.str("speaker").map(str::to_string),
                speaker_set: None,
            });
        }
        let player = g.node("player").map(Get);
        let named = |key: &str| match g.str(key) {
            Some(r) => {
                let k = roles.iter().position(|x| x.name == r.to_ascii_lowercase());
                k.map(Some).ok_or(format!("{key}: no role '{r}'"))
            }
            None => Ok(None),
        };
        let (cargo, guards) = (named("cargo")?, named("guards")?);
        for r in &roles {
            if let Some(e) = r.escort.as_ref().filter(|e| !roles.iter().any(|x| &x.name == *e)) {
                return Err(format!("roles.{}.escort: no role '{e}'", r.name));
            }
            for n in r.goal.iter().flat_map(|g| g.names.iter().chain(&g.to)) {
                let aboard = n == PASSENGER && g.node("passenger").is_some();
                if !aboard && n != PLAYER && !roles.iter().any(|x| &x.name == n) {
                    return Err(format!("roles.{}.goal: no role '{n}'", r.name));
                }
            }
        }
        let boarding = match g.node("boarding") {
            Some(n) => Some(BoardingDef::parse(Get(n), &role_names, &cond)?),
            None => None,
        };
        // Boarding is the mission's doing: the order only says which of the boarders' lines it is.
        let lists = roles.iter().enumerate().map(|(i, r)| (i, &r.orders));
        for (i, list) in lists.chain(waves.iter().map(|w| (w.role, &w.orders))) {
            let boarder = boarding.as_ref().is_some_and(|b| b.boarders.contains(&i) || b.rescue == Some(i));
            if !boarder && list.iter().any(|o| o.order == Order::Board) {
                return Err(format!(
                    "roles.{}.orders: board: the engine boards only for a group named in the mission's boarding: (boarders or rescue)",
                    roles[i].name
                ));
            }
        }
        for r in &roles {
            let back = r.orders.iter().find(|o| o.order == Order::Return);
            if back.is_some_and(|o| o.to.is_none()) && r.home.is_none() {
                return Err(format!("roles.{}.orders: return: needs to: or the role's home:", r.name));
            }
        }
        let hazards = match g.node("hazards") {
            Some(n) => {
                let h = super::hazards::Hazards::parse(Get(n)).map_err(|e| format!("missions.{id}: {e}"))?;
                // Hazards are laid once, at the start: whoever they lie around is there then.
                for r in h.around() {
                    match roles.iter().find(|x| x.name == r) {
                        None => return Err(format!("missions.{id}: hazards: around: unknown role '{r}'")),
                        Some(x) if x.arrive.is_some() => {
                            return Err(format!("missions.{id}: hazards: around: '{r}' comes only later (arrive:)"))
                        }
                        Some(_) => {}
                    }
                }
                h
            }
            None => Default::default(),
        };
        Ok(MissionDef {
            id: id.to_string(),
            others: Vec::new(),
            weight: 1.0,
            name: g.str("name").unwrap_or(id).to_string(),
            briefing: g.str("briefing").unwrap_or_default().to_string(),
            briefing_names: g.list("briefing_names"),
            player_class: player.and_then(|p| p.str("class")).filter(|c| *c != "choose").map(str::to_string),
            player_position: player.map(|p| vec3(p, "position", Vec3::ZERO)).unwrap_or(Vec3::ZERO),
            ambushed: player.and_then(|p| p.bool("ambushed")).unwrap_or(false),
            jump_points: match g.node("jump_points").and_then(|n| n.as_seq()) {
                // `collect` into a `Result` stops at the first one that is wrong.
                Some(list) => list.iter().map(|n| arrival(Get(n), &role_names)).collect::<Result<_, _>>()?,
                None => Vec::new(),
            },
            roles,
            waves,
            win,
            lose,
            draw,
            optional,
            orders: g.str("orders").unwrap_or_default().to_string(),
            tasks,
            timer,
            jump_only: g.bool("jump_only").unwrap_or(false),
            recovers_all: g.bool("recovers_all").unwrap_or(false),
            outcomes,
            chatter,
            debrief_names: {
                let said = |n: &crate::formats::yaml::Node| n.as_str().map(str::to_string);
                let names = |(k, v): &(String, _)| {
                    let v: &crate::formats::yaml::Node = v;
                    Some((k.clone(), v.as_seq()?.iter().filter_map(said).collect()))
                };
                g.map("debrief_names").iter().filter_map(names).collect()
            },
            names: Vec::new(),
            debrief: g.map("debrief").iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect(),
            debrief_if: {
                let list = g.node("debrief_if").and_then(|n| n.as_seq()).unwrap_or(&[]);
                let mut out = Vec::new();
                for (k, d) in list.iter().enumerate() {
                    let (d, at) = (Get(d), format!("debrief_if[{k}]"));
                    let result = d.str("result").filter(|r| RESULTS.contains(r));
                    out.push((
                        result.ok_or(format!("{at}: needs result: win, lose, draw, retreat or killed"))?.to_string(),
                        cond(d.str("when").ok_or(format!("{at}: needs when:"))?, &at)?,
                        d.str("text").ok_or(format!("{at}: needs text:"))?.to_string(),
                    ));
                }
                out
            },
            cutscene: {
                let mut out = Vec::new();
                for (when, n) in g.map("cutscene") {
                    if when != BEFORE && !RESULTS.contains(&when.as_str()) {
                        return Err(format!(
                            "cutscene.{when}: a cutscene plays before, or after win, lose, draw, retreat or killed"
                        ));
                    }
                    let id = n.as_str().filter(|t| !t.is_empty());
                    out.push((when.clone(), id.ok_or(format!("cutscene.{when}: needs a cutscene's id"))?.to_string()));
                }
                out
            },
            objects: ObjectDef::parse_list(g, classes)?,
            starfield_seed: g.num("starfield_seed").unwrap_or(1.0) as u64,
            environment: g.str("environment").map(str::to_string),
            hazards,
            sun: vec3(g, "sun", Vec3::new(-0.4, 0.45, -0.8)),
            order: g.num("order").unwrap_or(100.0) as i64,
            pack,
            cargo,
            guards,
            prisoners: g.bool("prisoners").unwrap_or(false),
            needs: g.node("needs").map(Get).and_then(|n| {
                let missile = n.str("missile")?.to_string();
                let text = n.str("text").unwrap_or("One of the craft must carry the weapon this mission needs");
                Some((missile, text.to_string()))
            }),
            flagship: g.str("flagship").map(str::to_string),
            jump: JumpDef::parse(g, &role_names, cond)?,
            secured,
            over,
            passenger: match g.node("passenger") {
                Some(n) => Some(PassengerDef::parse(Get(n), &role_names)?),
                None => None,
            },
            boarding,
            claim: match g.node("claim") {
                Some(n) => Some(ClaimDef::parse(Get(n), &role_names)?),
                None => None,
            },
            hostile: pairs(g, "hostile")?,
            friendly: pairs(g, "friendly")?,
        })
    }

    /// Puts the mission's own word about who fights whom (`hostile:`, `friendly:`) into a
    /// battle's rules. (`Arc::make_mut` copies rules that others share before it changes them; a
    /// mission without such a word leaves them shared.)
    pub fn take_sides(&self, rules: &mut std::sync::Arc<super::rules::Ruleset>) {
        if self.hostile.is_empty() && self.friendly.is_empty() {
            return;
        }
        let own = std::sync::Arc::make_mut(rules);
        self.hostile.iter().for_each(|(a, b)| own.set_hostile(a, b, true));
        self.friendly.iter().for_each(|(a, b)| own.set_hostile(a, b, false));
    }

    /// Whether the mission itself says that factions `a` and `b` are enemies in its battle
    /// (`Some(true)`) or leave each other alone (`Some(false)`).
    pub fn says_hostile(&self, a: &str, b: &str) -> Option<bool> {
        let same = |(x, y): &(String, String)| (x == a && y == b) || (x == b && y == a);
        match (self.friendly.iter().any(same), self.hostile.iter().any(same)) {
            (true, _) => Some(false),
            (_, true) => Some(true),
            _ => None,
        }
    }

    /// The actions for a result.
    pub fn outcome(&self, result: &str) -> &[action::Action] {
        self.outcomes.iter().find(|(r, _)| r == result).map(|(_, a)| a.as_slice()).unwrap_or(&[])
    }

    /// The cutscene that plays at `when`: [`BEFORE`] the battle, or after a result. (Nobody
    /// stands in for a result without one: being shot down does not show the scene of `lose`.)
    pub fn cutscene(&self, when: &str) -> Option<&str> {
        self.cutscene.iter().find(|(w, _)| w == when).map(|(_, id)| id.as_str())
    }

    /// The index of the role a campaign object stands in for: the first protected role
    /// (`protect: true`). `None` when the mission protects nothing.
    pub fn stand_in_role(&self) -> Option<usize> {
        self.roles.iter().position(|r| r.protect)
    }

    /// The index of the role a campaign object under *attack by the player* stands in for: the
    /// first that the mission turns on (`priority: true`).
    pub fn target_role(&self) -> Option<usize> {
        self.roles.iter().position(|r| r.priority)
    }

    /// The mission with help on its way: a flight that jumps in some time after the start and
    /// fights for the player, with its radio line. The briefing does not know of it.
    pub fn with_help(&self, help: &Reinforcement) -> MissionDef {
        let after = |seconds: f32| {
            let time = Box::new(Expr::Query(crate::script::battle::id::TIME, Vec::new()));
            Expr::Binary(crate::script::Op::Gt, time, Box::new(Expr::Num(seconds)))
        };
        let mut m = self.clone();
        m.roles.push(RoleDef {
            name: "help".into(),
            classes: vec![help.class.clone()],
            count: (help.count, help.count),
            faction: Some(help.faction.clone()),
            surprise: true,
            flight: true,
            speed: 150.0,
            at: Arrival { distance: 3000.0, bearing: None, spread: 200.0, ..Default::default() },
            arrive: Some(after(help.arrive)),
            ..RoleDef::empty()
        });
        if let Some(line) = &help.line {
            // (A moment later: first they are seen, then heard.)
            m.chatter.push(ChatterDef {
                when: after(help.arrive + 2.0),
                after: 0.0,
                line: line.clone(),
                voice: None,
                voice_clip: None,
                speaker: help.speaker.clone(),
                speaker_set: help.speaker_set,
            });
        }
        m
    }

    /// A copy of this mission with a campaign object standing in for its first protected
    /// role (see [`MissionDef::stand_in_role`]): a struck construction site (its
    /// facility's class and construction stage) or an attacked survey ship (its class,
    /// one of it). Fields of `s` left `None` keep the role's own.
    ///
    /// A copy, not an edit: the mission in the ruleset is shared by every battle that
    /// flies it, so the change must not leak into the next one.
    pub fn with_stand_in(&self, s: &StandIn) -> Result<MissionDef, String> {
        let r = match s.target {
            true => self.target_role().ok_or_else(|| format!("mission '{}' has no priority role", self.id))?,
            false => self.stand_in_role().ok_or_else(|| format!("mission '{}' has no protected role", self.id))?,
        };
        let mut m = self.clone();
        let role = &mut m.roles[r];
        if let Some(c) = &s.class {
            role.classes = vec![c.clone()];
        }
        if s.state.is_some() {
            role.state = s.state.clone().filter(|x| !x.is_empty());
        }
        if let Some(n) = s.count {
            role.count = (n, n);
        }
        if let Some(h) = s.hull {
            role.hull = h;
        }
        if let (Some(n), Some(k)) = (s.freighters, m.cargo) {
            m.roles[k].count = (n, n);
            // Nobody is paid for bringing home freighters that were never there.
            m.tasks.retain(|t| n > 0 || t.about != Some(k));
        }
        if let (Some(n), Some(k)) = (s.guards, m.guards) {
            m.roles[k].count = (n, n);
        }
        Ok(m)
    }
}

impl MissionDef {
    /// Whether the campaign's ship or station of `class` can stand in this mission's protected
    /// role: a station only for a station (a colony or a mine attacked near a base is not the
    /// base), a capital ship for anything. Without such a role it is an error to report.
    pub fn takes_ship(&self, rules: &crate::content::rules::Ruleset, class: &str) -> bool {
        let kind = |c: &str| rules.ship_id(c).map(|id| rules.ship(id).kind);
        let station = Some(crate::content::rules::ShipKind::Station);
        if kind(class) != station {
            return true;
        }
        self.stand_in_role().is_some_and(|r| self.roles[r].classes.first().is_some_and(|c| kind(c) == station))
    }

    /// The mission with the campaign's capital ships in it: the one `attacked` in the first
    /// protected role, and each of `escorts` beside the first protected role (or the player)
    /// as a role of its own, for each has its own modules and damage.
    pub fn with_ships(
        &self,
        attacked: Option<&ShipInBattle>,
        escorts: &[ShipInBattle],
        faction: Option<&str>,
    ) -> Result<MissionDef, String> {
        let mut m = self.clone();
        let fit = |r: &mut RoleDef, s: &ShipInBattle| {
            r.classes = vec![s.class.clone()];
            r.count = (1, 1);
            r.hull = s.hull;
            let own = || s.modules.iter().map(|(slot, class, _)| (slot.clone(), class.clone())).collect();
            r.modules = (!s.as_built).then(own);
            r.ship = Some((s.base, s.modules.iter().map(|(_, _, k)| *k).collect()));
            r.named = Some(s.name.clone());
            if s.faction.is_some() {
                r.faction.clone_from(&s.faction);
            }
        };
        let ward = m.stand_in_role();
        if let Some(s) = attacked {
            let r = ward.ok_or_else(|| format!("mission '{}' has no protected role", self.id))?;
            fit(&mut m.roles[r], s);
        }
        for (k, s) in escorts.iter().enumerate() {
            // Alternately to the right and the left, each pair farther out.
            let side = if k % 2 == 0 { 90.0 } else { -90.0 };
            let mut r = RoleDef {
                name: format!("escort_ship_{}", k + 1),
                faction: faction.map(str::to_string),
                at: Arrival {
                    distance: 700.0 * (k / 2 + 1) as f32,
                    bearing: Some([side, 0.0]),
                    // A ward that comes later is not there to stand beside.
                    from: ward.filter(|w| m.roles[*w].arrive.is_none()),
                    each: false,
                    spread: 0.0,
                    clear: None,
                    hangar: None,
                    portal: false,
                    docked: None,
                    jump_point: None,
                },
                ..RoleDef::empty()
            };
            fit(&mut r, s);
            m.roles.push(r);
        }
        Ok(m)
    }

    /// The race for a ship adrift (`claim:`) as the campaign has it: the hull she has left, and
    /// whether the player's side has brought somebody who can repair her in one visit.
    pub fn with_hulk(&self, hull: Option<f32>, rescue: bool) -> MissionDef {
        let mut m = self.clone();
        let Some(claim) = &self.claim else { return m };
        if let Some(hull) = hull {
            m.roles[claim.ship].hull = hull.clamp(0.05, 1.0);
        }
        for r in claim.sides.iter().filter_map(|s| s.rescue) {
            if !rescue && m.roles[r].protect {
                m.roles[r].count = (0, 0);
            }
        }
        m
    }

    /// The mission with the rest of the player's squadron in it: each craft, by class and
    /// name, a wingman role of its own beside the player, because each has its own fit,
    /// damage and pilot (which the battle's start gives it). They take the places of the
    /// wingmen the mission would have brought itself.
    pub fn with_squadron(&self, mates: &[(String, String)], spacing: f32) -> MissionDef {
        let mut m = self.clone();
        let mut places = mates.len() as u32;
        for r in m.roles.iter_mut().filter(|r| r.ai == AiRole::Wingman && r.arrive.is_none()) {
            let taken = places.min(r.count.1);
            r.count = (r.count.0.saturating_sub(taken), r.count.1 - taken);
            places -= taken;
        }
        for (k, (class, name)) in mates.iter().enumerate() {
            // Alternately to the right and the left, each pair farther out.
            let side = if k % 2 == 0 { -90.0 } else { 90.0 };
            m.roles.push(RoleDef {
                name: squadron_role(k),
                classes: vec![class.clone()],
                named: Some(name.clone()),
                ai: AiRole::Wingman,
                // Straight ahead, as the player starts. Without it they would face the player, as
                // everybody who comes from elsewhere does, and fly into each other at once.
                heading: Some([0.0, 0.0]),
                at: Arrival {
                    distance: spacing * (k / 2 + 1) as f32,
                    bearing: Some([side, 0.0]),
                    from: None,
                    each: false,
                    spread: 0.0,
                    clear: None,
                    hangar: None,
                    portal: false,
                    docked: None,
                    jump_point: None,
                },
                ..RoleDef::empty()
            });
        }
        m
    }

    /// The mission with the player's grapplers outside, by class, name and hull (0 to 1). Each is
    /// a role of its own that no condition brings in: the battle calls it when there is something
    /// to fetch (`mission::recovery`).
    pub fn with_grapplers(&self, tugs: &[(String, String, f32)]) -> MissionDef {
        let mut m = self.clone();
        for (k, (class, name, hull)) in tugs.iter().enumerate() {
            m.roles.push(RoleDef {
                name: format!("recovery_{}", k + 1),
                classes: vec![class.clone()],
                named: Some(name.clone()),
                hull: *hull,
                grappler: true,
                as_written: true,
                arrive: Some(Expr::Bool(false)),
                at: Arrival { spread: 0.0, jump_point: Some(JumpWay::Entry), ..Arrival::default() },
                ..RoleDef::empty()
            });
        }
        m
    }

    /// One of the mission's `random:` choices, drawn by `seed` and the choices' weights. Its star
    /// field, and with it the dice of the battle, are the seed's too. A mission without choices
    /// is itself.
    pub fn pick(&self, seed: u64) -> MissionDef {
        if self.others.is_empty() {
            return self.clone();
        }
        // The bits are spread (splitmix64), so that neighbouring seeds do not pick alike.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let mut left = (z >> 40) as f32 / (1u64 << 24) as f32 * self.choices().map(|m| m.weight).sum::<f32>();
        let drawn = self.choices().find(|m| {
            left -= m.weight;
            left < 0.0
        });
        let mut m = drawn.unwrap_or(self).clone();
        m.others.clear();
        m.starfield_seed ^= z >> 44;
        m
    }

    /// Every form the mission can take: itself, then its other `random:` choices.
    pub fn choices(&self) -> impl Iterator<Item = &MissionDef> {
        std::iter::once(self).chain(&self.others)
    }

    /// The mission with its dice already thrown: every role's number and its members' classes,
    /// from `seed`. The briefing then shows exactly the ships the battle will have. (A wave
    /// that calls a role again still throws its own.)
    pub fn settled(&self, seed: u64) -> MissionDef {
        let mut m = self.pick(seed);
        // A small generator of its own (xorshift64), so that the campaign's dice stay as they
        // are; 0 is the one state it cannot leave.
        let mut state = (seed ^ 0x9E37_79B9_7F4A_7C15).max(1);
        let mut below = |n: u32| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            ((state >> 32) % n.max(1) as u64) as u32
        };
        for r in m.roles.iter_mut().filter(|r| !r.settled && !r.classes.is_empty()) {
            let (lo, hi) = r.count;
            let n = lo + below(hi.saturating_sub(lo) + 1);
            r.count = (n, n);
            // (An empty role keeps its classes: what it *could* be is still asked of it.)
            if n > 0 {
                // (The die is thrown for a role that takes them in turn too: whether one role does
                // must not change what the next one gets.)
                let pick = |k: u32| {
                    let any = below(r.classes.len() as u32) as usize;
                    r.classes[if r.in_turn { k as usize % r.classes.len() } else { any }].clone()
                };
                r.classes = (0..n).map(pick).collect();
                r.settled = true;
            }
        }
        m
    }

    /// The mission against what is left of raiders that have fought before: its first enemy role
    /// is exactly `band` (class and hull), and nobody else comes. The enemy's other roles are
    /// there with nobody in them, so that what the objectives ask of them still has an answer.
    pub fn with_band(&self, band: &[(String, f32)]) -> MissionDef {
        let mut m = self.clone();
        let theirs = |r: &RoleDef| r.ai == AiRole::Enemy && !r.protect && r.faction.is_none();
        let Some(first) = m.roles.iter().position(theirs) else { return m };
        let empty: Vec<usize> = (0..m.roles.len()).filter(|&k| k != first && theirs(&m.roles[k])).collect();
        for &k in &empty {
            (m.roles[k].count, m.roles[k].arrive) = ((0, 0), None);
        }
        let r = &mut m.roles[first];
        r.classes = band.iter().map(|(class, _)| class.clone()).collect();
        r.hulls = band.iter().map(|(_, hull)| *hull).collect();
        r.count = (band.len() as u32, band.len() as u32);
        (r.settled, r.as_written, r.arrive) = (true, true, None);
        m.waves.retain(|w| w.role != first && !empty.contains(&w.role));
        // Nobody announces those who do not come.
        m.chatter.retain(|c| !empty.iter().any(|&k| asks_arrival(&c.when, k)));
        m
    }

    /// The mission against exactly the ships of `fleet` (`alien_bases.queue.classes`): each in
    /// the first enemy role that names its class, or else in the last of them; nobody else
    /// comes. A role that gets none stays, empty, for what the objectives ask of it.
    pub fn with_fleet(&self, fleet: &[String]) -> MissionDef {
        let mut m = self.clone();
        let theirs = |r: &RoleDef| r.ai != AiRole::Wingman && !r.protect && r.faction.is_none();
        let enemies: Vec<usize> = (0..m.roles.len()).filter(|&k| theirs(&m.roles[k])).collect();
        let Some(&last) = enemies.last() else { return m };
        let mut members: Vec<Vec<String>> = vec![Vec::new(); m.roles.len()];
        for class in fleet {
            let own = enemies.iter().copied().find(|&k| self.roles[k].classes.contains(class));
            members[own.unwrap_or(last)].push(class.clone());
        }
        for &k in &enemies {
            let r = &mut m.roles[k];
            r.count = (members[k].len() as u32, members[k].len() as u32);
            if !members[k].is_empty() {
                (r.classes, r.settled) = (std::mem::take(&mut members[k]), true);
            }
        }
        m.waves.retain(|w| !enemies.contains(&w.role));
        m
    }

    /// The mission sized for a planned raid (`alien_bases.raids.sizes`): its first enemy
    /// role flies `ships`, and an `escort` of that class joins as a role of its own.
    pub fn with_size(&self, ships: u32, escort: Option<&str>) -> MissionDef {
        let mut m = self.clone();
        if let Some(r) = m.roles.iter().position(|r| r.ai == AiRole::Enemy) {
            m.roles[r].count = (ships, ships);
            if let Some(e) = escort {
                let mut esc = m.roles[r].clone();
                esc.name = format!("{}_escort", esc.name);
                esc.classes = vec![e.to_string()];
                esc.count = (1, 1);
                esc.arrive = None;
                m.roles.push(esc);
            }
        }
        m
    }
}

/// Whether condition `e` asks if role `k` has arrived.
fn asks_arrival(e: &Expr, k: usize) -> bool {
    match e {
        Expr::Query(q, args) => {
            *q == crate::script::battle::id::ARRIVED && matches!(args.as_slice(), [Expr::Num(r)] if *r as usize == k)
        }
        Expr::Not(a) | Expr::Neg(a) => asks_arrival(a, k),
        Expr::Binary(_, a, b) => asks_arrival(a, k) || asks_arrival(b, k),
        _ => false,
    }
}

/// The role of the squadron's craft `k` ([`MissionDef::with_squadron`]).
pub fn squadron_role(k: usize) -> String {
    format!("squadron_{}", k + 1)
}

/// What a campaign battle puts in its mission's first protected role (see
/// [`MissionDef::with_stand_in`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StandIn {
    /// The class (ship or object id) it flies or stands as.
    pub class: Option<String>,
    /// Its model-set state (a construction stage such as `build_60`; empty: finished).
    pub state: Option<String>,
    /// How many of it.
    pub count: Option<u32>,
    /// The hull it has left, as a fraction.
    pub hull: Option<f32>,
    /// How many ships of the mission's `cargo` role fly along.
    pub freighters: Option<u32>,
    /// And of its `guards` role.
    pub guards: Option<u32>,
    /// It is what the player attacks: it takes the first `priority` role, not the first
    /// protected one.
    pub target: bool,
}

/// Ships of a friendly power that come to the player's help in a campaign battle
/// (`relations.allies`): see [`MissionDef::with_help`].
#[derive(Debug, Clone, PartialEq)]
pub struct Reinforcement {
    pub class: String,
    pub count: u32,
    /// The faction they count for in this battle: the player's.
    pub faction: String,
    /// Seconds from the start of the battle.
    pub arrive: f32,
    pub line: Option<String>,
    /// The voice set that says it, and its index in the rules' `voices`.
    pub speaker: Option<String>,
    pub speaker_set: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    fn parse(text: &str) -> Result<MissionDef, String> {
        let doc = yaml::parse(text).unwrap();
        let classes = vec!["comet".to_string(), "saucer".to_string(), "station".to_string()];
        MissionDef::parse("m", Get(&doc), 0, &classes, &["cadet".into(), "ace".into()])
    }

    #[test]
    fn a_mission_names_its_cutscenes() {
        let with = |cutscene: &str| {
            parse(&format!(
                "name: N\nplayer: {{class: comet}}\nroles: {{a: {{class: saucer, at: {{distance: 1km}}}}}}\n\
                 objectives: {{win: destroyed_all(a)}}\ncutscene: {cutscene}\n"
            ))
        };
        let m = with("{before: opening, win: triumph, killed: wake}").unwrap();
        assert_eq!(m.cutscene(BEFORE), Some("opening"));
        assert_eq!((m.cutscene("win"), m.cutscene("killed")), (Some("triumph"), Some("wake")));
        assert_eq!((m.cutscene("lose"), m.cutscene("draw")), (None, None));
        assert!(with("{after: x}").unwrap_err().contains("cutscene.after"));
        assert!(with("{win: [a, b]}").unwrap_err().contains("cutscene.win"));
    }

    #[test]
    fn a_briefing_fills_in_its_names() {
        let mut m = MissionDef {
            briefing: "%s asks for help near the %s system. %s waits.".into(),
            briefing_names: vec!["corporation".into(), "system".into()],
            ..Default::default()
        };
        m.name_briefing();
        assert_eq!(m.briefing, "{corporation} asks for help near the {system} system.  waits.");
        let known = |k: &str| (k == "system").then(|| "Vega".to_string());
        assert_eq!(m.brief(&known), "The corporation asks for help near the Vega system.  waits.");
        assert_eq!(m.brief(&|_| None), "The corporation asks for help near the frontier system.  waits.");
        m.briefing = "An open { stays".into();
        assert_eq!(m.brief(&|_| None), "An open { stays");
    }

    #[test]
    fn closing_words_name_the_battle() {
        let mut m = parse(
            "roles: {a: {class: comet}}\nobjectives: {win: alive(a)}\n\
             debrief: {win: '%s is safe. %s thanks you.', lose: The %s is lost}\n\
             debrief_names: {win: [system, corporation], lose: [probe]}\n",
        )
        .unwrap();
        m.name_briefing();
        assert_eq!(m.closing_words("win"), "Frontier is safe. the corporation thanks you.");
        m.names = vec![("system".into(), "Vega".into()), ("corporation".into(), "Acme".into())];
        assert_eq!(m.closing_words("win"), "Vega is safe. Acme thanks you.");
        assert_eq!((m.closing_words("lose"), m.closing_words("draw")), ("The probe is lost".into(), String::new()));
    }

    #[test]
    fn a_full_mission_parses() {
        let m = parse(
            "roles:\n  station: {class: station, ai: idle, protect: true, at: {distance: 1.5km}}\n  attackers: {class: [saucer, comet], count: [2, 4], at: {distance: 6km, from: station, bearing: random}}\n  late: {class: saucer, arrive: time > 90s}\n\
             waves:\n  - {role: attackers, when: time > 2min and alive(station), count: 2}\n\
             objectives: {win: destroyed_all(attackers), lose: destroyed(station) or not player_alive}\n\
             optional: {untouched: hull(station) > 90%}\n\
             timer: {after: 10min, then: draw}\n\
             outcomes: {win: [score(defended), salvage, 'relation(guard, +5)'], lose: [lose(station)]}\n\
             chatter:\n  - {when: arrived(late), line: Here they come}\n\
             debrief: {win: Well done}\n",
        )
        .unwrap();
        assert_eq!(m.roles.len(), 3);
        assert_eq!((m.roles[1].count, m.roles[1].at.from, m.roles[1].at.bearing), ((2, 4), Some(0), None));
        assert_eq!(m.roles[0].at.distance, 1500.0);
        assert!(m.roles[2].arrive.is_some() && m.waves[0].count == Some((2, 2)));
        assert_eq!(m.timer, Some((600.0, "draw".into())));
        assert_eq!(m.outcome("win").len(), 3);
        assert_eq!(m.outcome("retreat").len(), 0);
    }

    #[test]
    fn mistakes_are_reported_with_where() {
        let e = |t: &str| parse(t).unwrap_err();
        assert!(e("roles: {a: {class: nope}}\nobjectives: {win: alive(a)}\n").contains("roles.a.class"));
        assert!(e("roles: {a: {class: comet}}\nobjectives: {win: alive(b)}\n").contains("objectives.win"));
        assert!(e("roles: {a: {class: comet}}\n").contains("needs win"));
        assert!(e("roles: {a: {class: comet}}\nobjectives: {win: alive(a)}\noutcomes: {win: [fly(a)]}\n")
            .contains("unknown action"));
        assert!(e("roles: {a: {class: comet}}\nobjectives: {win: alive(a)}\nwaves: [{role: b, when: time > 1}]\n")
            .contains("unknown role"));
        assert!(e("roles: {player: {class: comet}}\nobjectives: {win: player_alive}\n").contains("reserved"));
    }

    #[test]
    fn a_settled_mission_has_one_number_and_a_class_for_each() {
        let m = parse(
            "roles:\n  raiders: {class: [saucer, comet], count: [2, 5]}\n  none: {class: comet, count: 0}\nobjectives: {win: destroyed_all(raiders)}\n",
        )
        .unwrap();
        let mut numbers = Vec::new();
        for seed in 0..40 {
            let s = m.settled(seed);
            let r = &s.roles[0];
            assert!(r.count.0 == r.count.1 && (2..=5).contains(&r.count.0) && r.classes.len() == r.count.0 as usize);
            assert_eq!(s, m.settled(seed), "the same seed settles the same");
            assert_eq!(s.settled(seed + 1), s, "and settling twice changes nothing");
            assert_eq!((s.roles[1].count, s.roles[1].classes.len()), ((0, 0), 1));
            numbers.push(r.count.0);
        }
        assert!((2..=5).all(|n| numbers.contains(&n)), "every number comes up: {numbers:?}");
    }

    #[test]
    fn classes_in_turn_bring_one_of_each() {
        let text = |turn: &str| {
            format!("roles:\n  raiders: {{class: [saucer, comet], count: 3{turn}}}\nobjectives: {{win: destroyed_all(raiders)}}\n")
        };
        let (m, by_lot) = (parse(&text(", in_turn: yes")).unwrap(), parse(&text("")).unwrap());
        let all = |m: &MissionDef| (0..20).map(|s| m.settled(s).roles[0].classes.clone()).collect::<Vec<_>>();
        assert!(all(&m).iter().all(|c| *c == ["saucer", "comet", "saucer"]), "{:?}", all(&m));
        assert!(all(&by_lot).iter().any(|c| *c != ["saucer", "comet", "saucer"]));
    }

    #[test]
    fn a_stand_in_replaces_the_first_protected_role_in_a_copy() {
        let m = parse(
            "roles:\n  raiders: {class: saucer, count: 3}\n  site: {class: station, protect: true, count: 2, state: build_60}\n  late: {class: comet, protect: true}\n\
             objectives: {win: destroyed_all(raiders), lose: destroyed(site)}\n",
        )
        .unwrap();
        assert_eq!(m.stand_in_role(), Some(1), "the first protected role, not the first role");
        let s = StandIn {
            class: Some("comet".into()),
            state: Some("build_25".into()),
            count: Some(1),
            hull: Some(0.4),
            ..Default::default()
        };
        let c = m.with_stand_in(&s).unwrap();
        assert_eq!(c.roles[1].classes, vec!["comet".to_string()]);
        assert_eq!((c.roles[1].state.as_deref(), c.roles[1].count), (Some("build_25"), (1, 1)));
        assert_eq!(c.roles[2].classes, vec!["comet".to_string()], "later protected roles untouched");
        assert_eq!(m.roles[1].classes, vec!["station".to_string()], "the original is unchanged");
        // Fields left out keep the role's own.
        let c = m.with_stand_in(&StandIn { class: Some("saucer".into()), ..Default::default() }).unwrap();
        assert_eq!((c.roles[1].state.as_deref(), c.roles[1].count), (Some("build_60"), (2, 2)));
        // No protected role: an error, not a silent change.
        let plain = parse("roles: {a: {class: comet}}\nobjectives: {win: alive(a)}\n").unwrap();
        assert!(plain.with_stand_in(&s).unwrap_err().contains("no protected role"));
    }

    #[test]
    fn a_mission_sized_for_a_raid_flies_that_many_and_its_escort() {
        let doc = crate::formats::yaml::parse("roles:\n  foes: {class: raider, count: [2, 3]}\n  pal: {class: fighter, ai: wingman}\nobjectives: {win: destroyed_all(foes)}\n").unwrap();
        let m = MissionDef::parse("t", Get(&doc), 0, &["raider".into(), "fighter".into()], &[]).unwrap();
        let sized = m.with_size(6, Some("fighter"));
        assert_eq!(sized.roles[0].count, (6, 6));
        assert_eq!(
            sized.roles.last().map(|r| (r.classes.clone(), r.count)),
            Some((vec!["fighter".to_string()], (1, 1)))
        );
        assert_eq!(m.with_size(4, None).roles.len(), m.roles.len());
    }

    #[test]
    fn a_mission_against_a_fleet_flies_exactly_its_ships() {
        let doc = crate::formats::yaml::parse("roles:\n  haulers: {class: barge, ai: idle, count: 2}\n  guards: {class: [raider, scout], count: [2, 3]}\n  pal: {class: fighter, ai: wingman}\nwaves:\n  - {role: guards, when: time > 9s}\nobjectives: {win: destroyed_all(haulers)}\n").unwrap();
        let classes = ["barge", "raider", "scout", "fighter", "ace"].map(String::from);
        let m = MissionDef::parse("t", Get(&doc), 0, &classes, &[]).unwrap();
        let fleet = ["barge", "scout", "ace", "raider"].map(String::from);
        let f = m.with_fleet(&fleet).settled(9);
        assert_eq!((f.roles[0].count, f.roles[1].count), ((1, 1), (3, 3)));
        assert_eq!(
            f.roles[1].classes,
            ["scout", "ace", "raider"],
            "one the mission does not know joins the last group"
        );
        assert_eq!(f.roles[2], m.settled(9).roles[2], "the player's side is as it was");
        assert!(f.waves.is_empty() && !m.waves.is_empty(), "and nobody else comes");
        // Without a hauler that role is empty, but still there for the objective.
        assert_eq!(m.with_fleet(&fleet[1..]).roles[0].count, (0, 0));
    }
}
