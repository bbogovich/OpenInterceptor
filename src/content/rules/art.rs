//! The `art:` part of a cockpit: pictures that take the place of the engine's drawn
//! instruments, and what the four dials mean (`gauges:`).
//!
//! Only *names* of pictures are read here; the textures are loaded once per battle by
//! [`crate::hud::art`]. Every entry is optional: an instrument without a picture is drawn
//! by the engine, so a cockpit can replace one instrument at a time.

use super::*;
use crate::formats::yaml::Node;

/// A picture that changes with a reading: one image per step, lowest first.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtPiece {
    /// Asset references, one per frame.
    pub frames: Vec<String>,
    /// Size in design pixels; `None`: the picture's own pixel size. Say it for a repaint
    /// with more pixels than the art it replaces.
    pub size: Option<[f32; 2]>,
    /// Frames per second, for pictures that animate on their own (the radar sweep).
    pub rate: f32,
    /// Its top left corner on the cockpit picture; `None`: centred on its instrument.
    pub at: Option<[f32; 2]>,
    /// One frame drawn by lot instead of all in turn.
    pub random: bool,
}

/// The shield display's pictures: each is laid over the others, centred on `ship_status`.
/// Frames run from "gone" (the first) to "undamaged" (the last).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShieldArt {
    pub shields_fore: Option<ArtPiece>,
    pub shields_aft: Option<ArtPiece>,
    pub armor_fore: Option<ArtPiece>,
    pub armor_aft: Option<ArtPiece>,
    pub hull: Option<ArtPiece>,
    /// What the five flash with when they are hit, in the order above.
    pub struck: [Option<ArtPiece>; 5],
}

/// The centre screen's art.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScreenArt {
    /// Drawn behind every MFD page (the original's green grid).
    pub image: Option<ArtPiece>,
    /// The target page shows a turning 3D picture of the target.
    pub picture: bool,
}

/// All the pictures of one cockpit (`art:`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CockpitArt {
    pub radar_front: Option<ArtPiece>,
    pub radar_rear: Option<ArtPiece>,
    /// One set of dial pictures, shared by `gauge1`–`gauge4`.
    pub gauges: Option<ArtPiece>,
    /// The speedometer: needle hard left, through centred (zero throttle), to hard right.
    pub speed: Option<ArtPiece>,
    /// Where the speed is printed, as fractions of the speedometer's rectangle.
    pub speed_number_at: Option<[f32; 2]>,
    pub shields: ShieldArt,
    pub screen: Option<ScreenArt>,
    /// The incoming-missile sign, blinking `rate` times a second in the two header slots
    /// (`enemy_lock` and `link`) while a missile homes on the player.
    pub missile_warning: Option<ArtPiece>,
    /// The animation in the left header slot (`enemy_lock`) while the ECM is on.
    pub ecm: Option<ArtPiece>,
    /// The right header slot (`link`): one picture per number of guns firing together,
    /// one gun first.
    pub link: Option<ArtPiece>,
    /// The beam weapons' charge bar (`beam_charge`), from empty to full.
    pub beam_charge: Option<ArtPiece>,
    /// Interference on the radar scopes while a hit is felt.
    pub noise: Option<ArtPiece>,
    /// An instrument's pictures as it breaks, one per step of `breaks:`.
    pub broken: std::collections::HashMap<String, ArtPiece>,
    /// An instrument that fails, and one that is broken (`flight.cockpit_faults`).
    pub failing: std::collections::HashMap<String, ArtPiece>,
    pub smashed: std::collections::HashMap<String, ArtPiece>,
}

/// What one of the dials `gauge1`–`gauge4` shows (`gauges: [..]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GaugeValue {
    /// Speed as a share of the top speed with afterburner.
    Speed,
    /// The energy left in the weapons capacitor.
    Energy,
    /// Shield strength, both facings.
    Shields,
    /// Hull strength.
    Hull,
    /// The beam weapons' recharge setting.
    BeamPower,
    /// The shields' recharge setting.
    ShieldPower,
    /// Power left for special systems: the budget less the beam and shield settings.
    SystemPower,
    /// Power left for the engines: the budget less everything in use.
    EnginePower,
}

impl GaugeValue {
    /// The words a rule file may use, in the order of the variants.
    pub const WORDS: [&'static str; 8] =
        ["speed", "energy", "shields", "hull", "beam_power", "shield_power", "system_power", "engine_power"];

    /// The meanings a cockpit that says nothing has.
    pub const DEFAULT: [GaugeValue; 4] = [GaugeValue::Speed, GaugeValue::Energy, GaugeValue::Shields, GaugeValue::Hull];

    /// The value a word names.
    pub fn parse(word: &str) -> Option<GaugeValue> {
        use GaugeValue::*;
        let all = [Speed, Energy, Shields, Hull, BeamPower, ShieldPower, SystemPower, EnginePower];
        Self::WORDS.iter().position(|w| w.eq_ignore_ascii_case(word)).map(|i| all[i])
    }
}

/// `frames:` is a list of pictures, or `{first: original:X.dll#100, count: 9}` for a run of
/// numbered original resources.
fn frames(node: &Node, at: &str, errors: &mut Vec<String>) -> Vec<String> {
    if let Some(list) = node.as_seq() {
        return list.iter().filter_map(|n| n.as_str().map(str::to_string)).collect();
    }
    let g = Get(node);
    let count = g.num("count").unwrap_or(0.0).clamp(0.0, 256.0) as u32;
    // The number after `#` counts up from the first picture's.
    let run = g.str("first").and_then(|f| {
        let (file, number) = f.rsplit_once('#')?;
        let number: u32 = number.parse().ok()?;
        Some((0..count).map(|i| format!("{file}#{}", number.saturating_add(i))).collect::<Vec<_>>())
    });
    run.filter(|r| !r.is_empty()).unwrap_or_else(|| {
        errors.push(format!("{at}: frames need a list, or {{first: <file>#<number>, count: <n>}}"));
        Vec::new()
    })
}

/// A two-number value, both above zero.
fn pair(g: Get, key: &str) -> Option<[f32; 2]> {
    g.nums(key).filter(|v| v.len() == 2 && v[0] > 0.0 && v[1] > 0.0).map(|v| [v[0], v[1]])
}

/// One entry such as `gauges: {frames: …, size: [w, h]}`.
fn piece(g: Get, key: &str, at: &str, errors: &mut Vec<String>) -> Option<ArtPiece> {
    let p = Get(g.node(key)?);
    let list = frames(p.node("frames")?, &format!("{at}.{key}"), errors);
    (!list.is_empty()).then(|| ArtPiece {
        frames: list,
        size: pair(p, "size"),
        rate: p.num("rate").unwrap_or(10.0).max(0.0),
        at: p.nums("at").filter(|v| v.len() == 2).map(|v| [v[0], v[1]]),
        random: p.bool("random").unwrap_or(false),
    })
}

/// Reads `art:` of cockpit `id`.
pub(super) fn cockpit_art(g: Get, id: &str, errors: &mut Vec<String>) -> CockpitArt {
    let Some(a) = g.node("art").map(Get) else { return CockpitArt::default() };
    let at = format!("cockpit {id}: art");
    let shields = a.node("shields").map(Get).map(|s| ShieldArt {
        shields_fore: piece(s, "shields_fore", &at, errors),
        shields_aft: piece(s, "shields_aft", &at, errors),
        armor_fore: piece(s, "armor_fore", &at, errors),
        armor_aft: piece(s, "armor_aft", &at, errors),
        hull: piece(s, "hull", &at, errors),
        struck: {
            let k = s.node("struck").map(Get);
            ["shields_fore", "shields_aft", "armor_fore", "armor_aft", "hull"].map(|n| piece(k?, n, &at, errors))
        },
    });
    let screen = a.node("screen").map(Get).map(|s| ScreenArt {
        image: s.str("image").map(|i| ArtPiece {
            frames: vec![i.to_string()],
            size: pair(s, "size"),
            rate: 0.0,
            at: None,
            random: false,
        }),
        picture: s.str("picture").is_some_and(|b| b == "true" || b == "yes"),
    });
    // Pictures by instrument name.
    let mut by_name = |key: &str| {
        let mut out = std::collections::HashMap::new();
        if let Some(b) = a.node(key).map(Get) {
            for (name, _) in a.map(key) {
                if let Some(p) = piece(b, name, &at, errors) {
                    out.insert(name.to_ascii_lowercase(), p);
                }
            }
        }
        out
    };
    let (broken, failing, smashed) = (by_name("broken"), by_name("failing"), by_name("smashed"));
    CockpitArt {
        radar_front: piece(a, "radar_front", &at, errors),
        radar_rear: piece(a, "radar_rear", &at, errors),
        gauges: piece(a, "gauges", &at, errors),
        speed: piece(a, "speed", &at, errors),
        speed_number_at: a.node("speed").map(Get).and_then(|s| pair(s, "number_at")),
        shields: shields.unwrap_or_default(),
        screen,
        missile_warning: piece(a, "missile_warning", &at, errors),
        ecm: piece(a, "ecm", &at, errors),
        link: piece(a, "link", &at, errors),
        beam_charge: piece(a, "beam_charge", &at, errors),
        noise: piece(a, "static", &at, errors),
        broken,
        failing,
        smashed,
    }
}

/// Reads `gauges:`: up to four meanings; dials not named keep the default one.
pub(super) fn gauges(g: Get, id: &str, errors: &mut Vec<String>) -> [GaugeValue; 4] {
    let mut out = GaugeValue::DEFAULT;
    let Some(list) = g.node("gauges").and_then(Node::as_seq) else { return out };
    for (slot, node) in out.iter_mut().zip(list) {
        match node.as_str().and_then(GaugeValue::parse) {
            Some(v) => *slot = v,
            None => errors.push(format!("cockpit {id}: gauges may be {}", GaugeValue::WORDS.join(", "))),
        }
    }
    out
}
