//! # The schemas of every mod file type
//!
//! | File | Schema |
//! |---|---|
//! | `pack.yaml` | [`pack`] — the manifest |
//! | `rules/*.yaml`, `campaign/*.yaml` | [`rules`] — definitions (ships, beams, behaviours…) and global settings |
//! | `scenarios/*.yaml` | [`scenario`] — a testbed arena |
//!
//! Each schema is built from [`super::schema`] types; the field `doc` strings appear in
//! editors (through the JSON Schema files) and on the docs site.

use super::rules::GaugeValue;
use super::schema::{f, Field, Ty, Unit};

fn name() -> Ty {
    Ty::Name
}
fn names() -> Ty {
    Ty::List(Box::new(Ty::Name))
}
fn dist() -> Ty {
    Ty::Qty(Unit::Distance)
}
fn time() -> Ty {
    Ty::Qty(Unit::Time)
}
fn rgb() -> Ty {
    Ty::Numbers(3)
}

/// `pack.yaml`.
pub fn pack() -> Ty {
    Ty::Struct(vec![
        f("id", name(), "unique id: a-z, 0-9, - and _"),
        f("name", Ty::Text, "shown in the launcher"),
        f("version", Ty::Text, "the pack's own version"),
        f("description", Ty::Text, "one or two sentences for the launcher"),
        f("kind", Ty::Enum(&["campaign", "addon", "library"]), "campaign, addon (default) or library"),
        f("parent", name(), "campaigns: the campaign this one extends"),
        f("targets", Ty::List(Box::new(Ty::Text)), "addons: campaigns it applies to ([\"*\"] = all)"),
        f("depends", names(), "packs that must load first"),
        f("requires_original", Ty::Bool, "true when the pack reads the player's Interceptor CD"),
        f("format", Ty::Num, "mod-format version the pack was written for"),
        f("authors", Ty::Text, "informational"),
        f("licence", Ty::Text, "informational"),
    ])
}

fn faction() -> Ty {
    Ty::Def(vec![
        f("name", Ty::Text, "display name"),
        f("color", rgb(), "radar and HUD colour, 0..1"),
        f("called", Ty::Text, "what a sentence calls it (the Dominion): {foe} in words, and a contact's owner"),
        f("hostile", names(), "faction ids this faction fights"),
    ])
}

/// `ai_near` and `ai_far` of a beam.
const GUN_USE: Ty = Ty::Enum(&["preferred", "normal", "never"]);

fn beam() -> Ty {
    Ty::Def(vec![
        f("name", Ty::Text, "display name"),
        f("damage", Ty::Num, "damage per hit"),
        f("energy_cost", Ty::Num, "energy per shot"),
        f("rate_of_fire", Ty::Num, "shots per second per mount"),
        f("speed", Ty::Num, "bolt speed, m/s"),
        f("range", dist(), "reach (2.4km, 2400m; a plain number is metres)"),
        f("shield_factor", Ty::Num, "shield points lost per point of damage they stop (1)"),
        f("hit_points", Ty::Num, "a mount's hit points, struck by damage.system_table (0 = cannot be damaged)"),
        f(
            "effect",
            Ty::Enum(&["normal", "systems"]),
            "systems: the struck shield absorbs 1:1 and the rest strikes systems only (the Tachyon Pulser)",
        ),
        f("repair_slowdown", Ty::Num, "effect: systems: the target repairs this many times more slowly (1)"),
        f("knock", Ty::Num, "how hard a hit shoves the ship: m/s for a 10-tonne ship (0)"),
        f("ai_near", GUN_USE, "skill.choose_guns: how gladly pilots pick it within flight.ai.gun_split (normal)"),
        f("ai_far", GUN_USE, "skill.choose_guns: how gladly pilots pick it beyond flight.ai.gun_split (normal)"),
        f(
            "psi",
            Ty::Struct(vec![
                f("bonus", Ty::Num, "added to attacker's minus target's psionics for the chance, % (10)"),
                f("panic_above", Ty::Num, "100 - bravery above this panics, below it flees (40)"),
                f("control_above", Ty::Num, "100 - bravery above this turns on its own side (80)"),
                f("lasts", Ty::List(Box::new(time())), "[shortest, longest] effect ([30s, 120s])"),
            ]),
            "hits do no damage and strike the pilot's mind (never the player's own)",
        ),
        f(
            "numbs",
            Ty::Struct(vec![
                f(
                    "per_shot",
                    Ty::Qty(Unit::Fraction),
                    "the share of its turn rate that each shot costs the craft that fires (10%)",
                ),
                f("most", Ty::Qty(Unit::Fraction), "the most that any number of shots costs (50%)"),
                f("recovers", time(), "how long it takes to get that much back (2s)"),
                f("spares", Ty::List(Box::new(Ty::Name)), "factions whose pilots do not feel it"),
            ]),
            "firing it makes the firing craft turn more slowly for a moment",
        ),
        f("color", rgb(), "bolt colour (a far-off bolt is a thin line of it; look: takes its defaults from it)"),
        f("look", beam_look(), "how its bolts are drawn; changes nothing in the fight"),
        f("sound", Ty::Asset, "firing sound"),
    ])
}

/// A beam's `look:` ([`super::beam_look`]).
fn beam_look() -> Ty {
    // Sparks and trail specks both fade from one colour to another.
    let particles = |own: Vec<Field>| {
        let mut all = own;
        all.push(f("life", time(), "how long each lasts (sparks 0.8s, trail 0.1s)"));
        all.push(f("size", dist(), "diameter of each (sparks 0.4m, trail 0.3m)"));
        all.push(f("from", rgb(), "colour at first (the beam's color, paler)"));
        all.push(f("to", rgb(), "colour at the end (the beam's color, darker)"));
        Ty::Struct(all)
    };
    Ty::Struct(vec![
        f(
            "texture",
            Ty::Asset,
            "picture of the bolt: rows run across it (rim, core, rim), columns repeat along it; black adds no light",
        ),
        f("frames", Ty::Num, "animation frames stacked downwards in texture (1); original:NAME knows its own"),
        f("frame_time", time(), "how long each frame shows (0.067s, or as the original texture says)"),
        f("core", rgb(), "without texture: colour of the bolt's centre (color, near white)"),
        f("edge", rgb(), "without texture: colour towards its rims (color)"),
        f("width", Ty::List(Box::new(Ty::Num)), "metres across at the [tail, head] ([0.6, 1.4])"),
        f("length", dist(), "full length (75 ms of flight, at most 200m)"),
        f("start_length", dist(), "length as it leaves the gun (40 % of length)"),
        f("grow", time(), "time from start_length to length (0.15s)"),
        f("brightness", Ty::Qty(Unit::Fraction), "how much light it adds (90%)"),
        f(
            "tip",
            Ty::Struct(vec![
                f("size", dist(), "diameter; 0 = none (2.5 x the head's width)"),
                f("color", rgb(), "its colour (core)"),
            ]),
            "round glow on the head",
        ),
        f(
            "sparks",
            particles(vec![
                f("count", Ty::Num, "how many a hit throws, 0-64 (12)"),
                f("speed", Ty::Num, "how fast they fly apart, m/s (15)"),
            ]),
            "thrown out where a bolt strikes",
        ),
        f(
            "trail",
            particles(vec![
                f("rate", Ty::Num, "specks per second (200)"),
                f("spread", dist(), "how far off its path they appear (0.5m)"),
            ]),
            "specks shed from the tail (none unless given)",
        ),
    ])
}

fn missile() -> Ty {
    Ty::Def(vec![
        f("name", Ty::Text, "display name"),
        f("speed", Ty::Num, "top speed, m/s"),
        f("duration", time(), "flight time before self-destruct"),
        f("impact_damage", Ty::Num, "damage on a direct hit"),
        f("proximity_damage", Ty::Num, "damage from the proximity fuse"),
        f("knock", Ty::Num, "how hard it shoves what it damages: m/s for a 10-tonne ship, per point of damage (0)"),
        f(
            "spin",
            Ty::Num,
            "how hard it sends what it damages spinning: degrees a second for a 10-tonne ship, per point of damage (0)",
        ),
        f("proximity_radius", dist(), "proximity fuse radius"),
        f("mass", Ty::Num, "kg per round carried (flight.drive)"),
        f(
            "launcher_hit_points",
            Ty::Num,
            "a launcher's hit points, struck by damage.system_table (0 = cannot be damaged)",
        ),
        f("lead_speed", Ty::Num, "homing leads the target as if it flew at this speed, m/s (0 = pure pursuit)"),
        f("turn_rate", Ty::Num, "degrees per second while homing"),
        f("lock_time", time(), "seconds in the lock cone to lock on"),
        f("color", rgb(), "trail colour"),
        f("sound", Ty::Asset, "launch sound"),
        f("explosion", name(), "effect id of its detonation"),
        f(
            "guidance",
            Ty::Enum(&["homing", "dumbfire", "sidestep", "parallax", "cloaked_wait", "cluster", "doppelganger"]),
            "how it steers (default homing)",
        ),
        f(
            "damage",
            Ty::Enum(&["normal", "bypass_shields", "enveloping", "permeator"]),
            "how the warhead's damage lands",
        ),
        f("decoys", Ty::Num, "parallax: decoys released at launch (default 2)"),
        f(
            "cluster",
            Ty::Struct(vec![
                f("missile", name(), "submunition missile id"),
                f("count", Ty::Num, "how many"),
                f("at", dist(), "split this close to the target"),
            ]),
            "cluster: what it splits into",
        ),
        f("trigger_range", dist(), "cloaked_wait: wakes when a hostile comes this close"),
        f("fuse", time(), "a Nova bomb: no contact detonation; it goes off this long after launch (0 = none)"),
        f("launcher_rate", Ty::Num, "shots per second from its launcher (0 = the engine's refire)"),
        f("flight", Ty::Enum(&["engine", "original"]), "original: straight for 250 ms, slowing in hard turns"),
        f(
            "pass_fuse",
            dist(),
            "also go off this close to the target when more than 45 deg off it (0 = proximity fuse)",
        ),
        f(
            "blast",
            Ty::Struct(vec![
                f("impact", dist(), "impact damage to every object this close (15m)"),
                f("radius", dist(), "proximity damage to every object out to this (200m)"),
            ]),
            "the warhead hits every object round it, with no falloff",
        ),
        f("dud_on_expiry", Ty::Bool, "running out of fuel leaves a dud: no explosion"),
        f("drag", Ty::Num, "flight: original: space drag per second (2); it settles at its push / drag (0 = none)"),
        f(
            "side_thrust",
            Ty::Struct(vec![
                f("per_degree", Ty::Num, "sideways push, m/s2 per degree off the nose (2.5)"),
                f("beyond", Ty::Num, "only towards a target further off the nose than this, degrees (10)"),
            ]),
            "sidestep: thrusters that push it towards the target, in place of the engine's weave",
        ),
        f("lose_lock_beyond", Ty::Num, "the lock is lost beyond this many degrees off the nose (0 = never)"),
        f("hit_points", Ty::Num, "what a beam bolt must beat to destroy it (10-500)"),
        f("max_life", time(), "its flight time is held to this (0 = duration)"),
        f(
            "images",
            Ty::Struct(vec![
                f("count", Ty::Num, "how many (2)"),
                f("offset", dist(), "how far to the side (20m)"),
                f("after", time(), "how long after launch (1s)"),
            ]),
            "decoy images beside it",
        ),
        f(
            "retarget_every",
            Ty::List(Box::new(time())),
            "[min, max]: hostile pilots switch to its decoy at this interval",
        ),
        f(
            "intercept",
            Ty::Struct(vec![
                f("ships", Ty::Num, "how many hostile AI craft go to shoot it down"),
                f("escorts", Ty::Num, "how many more fly with them (0)"),
            ]),
            "with fuse: hostile AI craft go for it in flight (needs flight.beams_hit_missiles)",
        ),
        f("ends_battle_after", time(), "with fuse: the battle is over this long after the detonation (battle_over)"),
        f(
            "warnings",
            Ty::List(Box::new(Ty::Struct(vec![
                f("at", time(), "seconds after launch"),
                f("line", Ty::Name, "a voice line of the launcher's wingmen (their voice set)"),
                f("text", Ty::Text, "a line for the message display (@key allowed)"),
            ]))),
            "with fuse: radio lines on the way",
        ),
    ])
}

fn swaps() -> Ty {
    Ty::Dict(Box::new(Ty::Asset))
}

fn modelset() -> Ty {
    Ty::Def(vec![
        f("intact", Ty::Asset, "the normal model (all its LODs)"),
        f("scale", Ty::Num, "model units to metres"),
        f("textures", swaps(), "texture name: replacement, always applied"),
        f(
            "damage",
            Ty::List(Box::new(Ty::Struct(vec![
                f("below", Ty::Qty(Unit::Fraction), "applies while the hull is below this fraction"),
                f("textures", swaps(), "texture name: replacement"),
            ]))),
            "damage levels as the hull falls (cumulative)",
        ),
        f(
            "states",
            Ty::Dict(Box::new(Ty::Struct(vec![
                f("model", Ty::Asset, "a mesh replacing the intact one in this state (construction stages)"),
                f("debris", name(), "debris set used when destroyed in this state"),
                f("textures", swaps(), "texture name: replacement"),
            ]))),
            "named conditions: build_25, destroyed … (scenario objects pick one with state:)",
        ),
        f("debris", name(), "debris set id used when destroyed"),
        f("destroyed_effect", name(), "effect id of the explosion"),
        f(
            "lights",
            Ty::List(Box::new(Ty::Struct(vec![
                f("at", Ty::Numbers(3), "where, in the model's own space"),
                f("size", Ty::Num, "metres across the glow (1)"),
                f("color", rgb(), "0..1 (white)"),
                f("pulse", time(), "from bright to dim and back (0: steady)"),
            ]))),
            "lamps that glow whatever the sun does",
        ),
    ])
}

fn debris() -> Ty {
    let pair = || Ty::List(Box::new(Ty::Num));
    Ty::Def(vec![
        f("pieces", Ty::List(Box::new(Ty::Asset)), "piece models, in the object's own model space"),
        f("pick", pair(), "[min, max] pieces thrown, chosen at random"),
        f("speed", pair(), "[min, max] outward speed, m/s"),
        f("spin", pair(), "[min, max] tumble, degrees per second"),
        f("life", time(), "how long the pieces last"),
        f(
            "chunks",
            Ty::Struct(vec![
                f("models", Ty::List(Box::new(Ty::Asset)), "generic rubble models"),
                f("count", Ty::Num, "how many"),
                f("speed", pair(), "[min, max] m/s"),
            ]),
            "generic rubble",
        ),
    ])
}

fn effect() -> Ty {
    Ty::Def(vec![
        f("size", Ty::Num, "fireball size: × the object's radius (missiles: metres)"),
        f("duration", time(), "how long it lasts"),
        f("color", rgb(), "fireball colour"),
        f("shockwave", Ty::Bool, "an expanding ring of light"),
        f("sound", Ty::Text, "sound event name or asset"),
    ])
}

/// Fields shared by `ships` and `objects`.
fn ship() -> Ty {
    Ty::Def(vec![
        f("name", Ty::Text, "display name"),
        f("description", Ty::Text, "one line for the viewer and encyclopaedia"),
        f(
            "kind",
            Ty::Enum(&["fighter", "freighter", "capital", "drone", "station", "probe", "mine", "debris", "ground"]),
            "what sort of object it is",
        ),
        f("faction", name(), "owning faction id"),
        f("model_set", name(), "the look: a model set id (instead of model and debris)"),
        f("model", Ty::Asset, "model reference: models/x.obj or original:MESH (shorthand for a model set)"),
        f("model_scale", Ty::Num, "model units to metres"),
        f("playable", Ty::Bool, "the player may fly it"),
        f("cockpit", name(), "cockpit id for the player's view"),
        f(
            "voice",
            Ty::Either(Box::new(name()), Box::new(names())),
            "the radio voice set its pilot speaks with (voices.<id>), or several that the craft of a battle take in turn",
        ),
        f("crew_label", Ty::Text, "who flies it, shown on the target screen under its picture"),
        f("hit_points", Ty::Num, "hull points"),
        f("armor", Ty::Num, "armour points (absorbed after shields)"),
        f("shields", Ty::Num, "shield points per facing (fore and aft)"),
        f(
            "fitted",
            Ty::Struct(vec![
                f("shield", Ty::Asset, "the shield it carries: protection from that definition"),
                f("armor", Ty::Asset, "the armour it carries"),
                f("engine", Ty::Asset, "the engine it carries: its special is the thrust in kN"),
            ]),
            "default equipment whose protection sets shields/armor (e.g. an original: section)",
        ),
        f(
            "shield_recharge",
            Ty::Num,
            "shield points per second at full charge (per facing, or shared with power.balance: share)",
        ),
        f("shield_delay", Ty::Qty(Unit::Time), "how long after a hit its shields do not recharge (0)"),
        f(
            "protection_scale",
            Ty::Struct(vec![
                f("shields", Ty::Num, "multiplies each shield bank (1)"),
                f("armor", Ty::Num, "multiplies each armour bank (1)"),
            ]),
            "a class that holds more than its fitted equipment gives",
        ),
        f(
            "fits",
            Ty::List(Box::new(Ty::Struct(vec![
                f("tech", Ty::Numbers(2), "the rival's tech level, [from, to] (1 outside a campaign)"),
                f("level", Ty::Numbers(2), "the difficulty level's index, [from, to] (0 = the easiest)"),
                f("topic", name(), "only once the player has researched this topic"),
                f("chance", Ty::Qty(Unit::Fraction), "the chance it applies (100%)"),
                f("per_level", Ty::Qty(Unit::Fraction), "added per difficulty level"),
                f("per_month", Ty::Qty(Unit::Fraction), "added per campaign month"),
                f("rating", Ty::Numbers(2), "its faction's rating, [from, to] (escalation:; 0 outside a campaign)"),
                f("per_rating", Ty::Qty(Unit::Fraction), "added per point of rating above the lowest asked for"),
                f("beams", Ty::List(Box::new(name())), "its beams, one id per mount (same: leave that mount as it is)"),
                f("missiles", Ty::Dict(Box::new(Ty::Num)), "its missiles: {id: rounds}"),
                f("shields", Ty::Num, "shield points per facing"),
                f("armor", Ty::Num, "armour points"),
                f(
                    "fitted",
                    Ty::Struct(vec![
                        f("shield", Ty::Asset, "the shield it carries: protection from that definition"),
                        f("armor", Ty::Asset, "the armour it carries"),
                    ]),
                    "equipment whose protection sets shields/armor",
                ),
                f("accumulator_shields", Ty::Bool, "its shields drink ordinary hits"),
                f("psi_guard", Ty::Num, "taken off a psi beam's chance, %"),
                f("systems", Ty::List(Box::new(name())), "systems added to the class's own"),
            ]))),
            "what each ship really carries: layers, each replacing what it names when it applies",
        ),
        f(
            "better",
            super::escalation::better_type(),
            "what its pilots come in instead once their faction's rating is high enough (hostile ones, in a campaign)",
        ),
        f("mass", Ty::Num, "hull mass in kg, before shields, missiles and systems (flight.drive)"),
        f("missiles_kill", Ty::Bool, "any missile that harms it destroys it, whatever it has left (no)"),
        f("steady", Ty::Bool, "too massive to be shoved or spun by shots and missiles until it is disabled (no)"),
        f("thrust", Ty::Num, "engine thrust in kN (flight.drive; or fitted: {engine: …})"),
        f(
            "ai_speed",
            Ty::Either(
                Box::new(Ty::Num),
                Box::new(Ty::Struct(vec![
                    f("min", Ty::Num, "lowest factor"),
                    f("max", Ty::Num, "highest factor (each ship rolls one in between)"),
                    f("level_step", Ty::Num, "added per difficulty level"),
                ])),
            ),
            "AI drive factor S (flight.drive): acceleration S × throttle, top speed S / drag",
        ),
        f(
            "ai_turn",
            Ty::Struct(vec![
                f("pitch", Ty::Num, "radians per second"),
                f("yaw", Ty::Num, "radians per second"),
                f("roll", Ty::Num, "radians per second"),
            ]),
            "AI pilots of this class turn at these fixed rates, with no damping",
        ),
        f("max_speed", Ty::Num, "top speed, m/s"),
        f("acceleration", Ty::Num, "m/s²"),
        f("roll_rate", Ty::Num, "degrees per second"),
        f("pitch_rate", Ty::Num, "degrees per second at rest"),
        f("yaw_rate", Ty::Num, "degrees per second at rest"),
        f("angular_damp", Ty::Num, "0 tight … 10 loose"),
        f("lock_speed", Ty::Num, "speed at which pitch and yaw fall to zero, m/s"),
        f("vct", Ty::Bool, "fitted with vector control thrusters"),
        f("atmosphere_max_speed", Ty::Num, "top speed in air of density 1 (default 60 % of max_speed)"),
        f("lift", Ty::Num, "forward speed at which the wings carry the craft's weight; 0 = no wings"),
        f("hover", Ty::Bool, "hovers: vertical thrust cancels gravity"),
        f("atmospheric", Ty::Bool, "can enter an atmosphere (default true)"),
        f(
            "silhouette",
            Ty::Asset,
            "the craft from above, nose up, white on transparent: the ship status display's centre",
        ),
        f(
            "crewed",
            Ty::Bool,
            "has a pilot who can be hurt or killed (default: fighters, freighters, capitals and drones)",
        ),
        f("energy", Ty::Num, "energy pool for beams, afterburner and cloak (default power.energy)"),
        f("energy_recharge", Ty::Num, "pool recharge per second at full beam charge (default power.energy_recharge)"),
        f("beams", names(), "one beam id per mount"),
        f("missiles", Ty::Dict(Box::new(Ty::Num)), "missile id: count, one rack each"),
        f("systems", names(), "fitted systems (replaces the default list)"),
        f("repair_rate", Ty::Num, "hit points per second the crew repairs"),
        f("capturable", Ty::Bool, "can be captured with a tractor beam when disabled"),
        f(
            "towable",
            Ty::Bool,
            "can be towed away even when not disabled (cargo containers); a mounted one is torn off",
        ),
        f("recovery", Ty::Num, "how many times flight.disabled.recovers its crew needs once it is disabled (1; 0 = never)"),
        f("kill_points", Ty::Num, "added to the kill points of the pilot who shoots it down (by default by its kind)"),
        f("cargo", Ty::Bool, "a cargo container: counted by the cargo(role) mission query"),
        f("behaviour", name(), "AI behaviour id"),
        f(
            "personalities",
            Ty::Dict(Box::new(Ty::Num)),
            "behaviours its AI pilots are drawn from, with weights: {bold: 3, cautious: 1}",
        ),
        f("pilot_grade", Ty::Num, "AI ships of this class: their pilot's grade (flight.pilot_grades)"),
        f("auto_resolve", super::autoresolve::Weights::schema(), "campaign auto-resolve: base attack C and defence D"),
        f(
            "grade_rise",
            Ty::Struct(vec![
                f("from_month", Ty::Num, "campaign month (0 = the first) it starts"),
                f("chance", Ty::Qty(Unit::Fraction), "chance at month 0"),
                f("per_month", Ty::Qty(Unit::Fraction), "added per month"),
                f("grade", Ty::Num, "the grade"),
            ]),
            "campaign battles: AI pilots of the class may fly at a higher grade later on",
        ),
        f("psi_guard", Ty::Num, "taken off the chance of a psi beam working on its pilot, % (0)"),
        f(
            "accumulator_shields",
            Ty::Bool,
            "an ordinary hit on a raised shield bank does no damage and adds a quarter of itself to it",
        ),
        f("turret_arc", Ty::Qty(Unit::Angle), "beams can aim this far off the nose (turrets)"),
        f("glide", Ty::Bool, "AI pilots move it in any direction without turning it (no)"),
        f("hidden_guns", Ty::Bool, "beams leave the hull on the side of the target, whichever way it faces (no)"),
        f("self_destruct", Ty::Bool, "it blows itself up when it is disabled (no)"),
        f(
            "self_destruct_after",
            Ty::Num,
            "it blows itself up when it is disabled for the so-many-th time, unless the mission wants it stopped (0 = never)",
        ),
        f("free_jump", Ty::Bool, "it can leave a battle from anywhere, not only from jump points (no)"),
        super::superweapon::Superweapon::schema(),
        super::portal::Portal::schema(),
        f(
            "aim_ring",
            Ty::Qty(Unit::Distance),
            "it is hollow: gunners and missiles aim at the nearest point of a circle this large round its long axis, in the model's own metres (0: at its middle)",
        ),
        f("debris", Ty::List(Box::new(Ty::Asset)), "wreckage models"),
        f("engine_color", rgb(), "engine glow colour"),
        f(
            "modules",
            Ty::List(Box::new(Ty::Struct(vec![
                f("slot", Ty::Text, "attachment point: its index (original meshes) or slot name (OBJ slot_<name>)"),
                f("at", Ty::Numbers(3), "instead of slot: model-space position, metres (engine axes)"),
                f("facing", Ty::Numbers(3), "with at: the direction the module's front faces ([0, 0, -1])"),
                f("class", name(), "the module's object id"),
                f("chance", Ty::Qty(Unit::Fraction), "the chance it is there when the station is placed (100 %)"),
            ]))),
            "stations: modules mounted at the model's attachment points or at given positions",
        ),
        f(
            "hard_points",
            Ty::List(Box::new(Ty::Struct(vec![
                f("name", Ty::Name, "its id"),
                f("hit_points", Ty::Num, "its own hit points"),
                f("at", Ty::Numbers(3), "centre in model space, metres (engine axes)"),
                f("radius", dist(), "direct hits landing within this distance strike it"),
                f("message", Ty::Text, "said when it is destroyed (@key allowed)"),
                f(
                    "hits",
                    Ty::Enum(&["direct", "any"]),
                    "direct: only direct beam and missile hits (default); any: every hit",
                ),
                f("explosion", dist(), "radius of the blast shown when it falls (0 = none)"),
            ]))),
            "stations: weak points that take direct hits while the shields are down",
        ),
        f(
            "destroyed_when",
            Ty::Enum(&["hull", "hard_points", "either"]),
            "what destroys it: hull at 0 (default), all hard points at 0, or either",
        ),
        f(
            "minefields",
            Ty::List(Box::new(Ty::Struct(vec![
                f("mine", name(), "the mine's object id"),
                f("count", Ty::Num, "mines per ring"),
                f("radius", dist(), "ring radius (1km)"),
                f("center", Ty::Numbers(3), "ring centre in model space ([0, 0, 0])"),
                f("rings", Ty::List(Box::new(Ty::Numbers(3))), "each ring's yaw, pitch, roll in degrees ([[0, 0, 0]])"),
                f("chance", Ty::Qty(Unit::Fraction), "the chance the field is laid (100 %)"),
            ]))),
            "mines laid around the object when it is placed",
        ),
        f("shield_generator", Ty::Bool, "modules: while one survives, its station's shields work"),
        f(
            "shield_capacity",
            Ty::Num,
            "generator modules: the hub's shield_pool maximum while it is the first standing generator",
        ),
        f(
            "shield_pool",
            Ty::Struct(vec![
                f("recharge", Ty::Num, "points per second while a generator stands (default 2)"),
                f(
                    "on_generator_lost",
                    Ty::Enum(&["keep", "drop"]),
                    "keep the points without recharging, or drop to 0 (default drop)",
                ),
            ]),
            "stations: one shield pool instead of fore and aft banks",
        ),
        f("shielded_by_hub", Ty::Bool, "modules: hits drain the hub's shield_pool while it holds points"),
        f(
            "damage_model",
            Ty::Enum(&["ship", "station"]),
            "station: hits past the shields go straight to the hull (no armour, difficulty factor or system hits)",
        ),
        f(
            "point_defence",
            Ty::Struct(vec![
                f("range", dist(), "reach (default 800m)"),
                f("rate", Ty::Num, "shots per second (default 3)"),
                f("chance", Ty::Qty(Unit::Fraction), "chance a shot destroys the missile (default 35%)"),
                f("energy", Ty::Num, "energy per shot (default 4)"),
            ]),
            "guns that shoot down hostile missiles",
        ),
        f(
            "probe",
            Ty::Struct(vec![
                f("sensors", dist(), "its side's radar sees every contact this close to the probe"),
                f("jamming", dist(), "hostile ships this close have half radar range and lock missiles at half speed"),
            ]),
            "sensor and jamming probes",
        ),
    ])
}

/// `frames:`: a list of pictures or a run of numbered original resources.
fn frames_field() -> Field {
    f(
        "frames",
        Ty::Either(
            Box::new(Ty::List(Box::new(Ty::Asset))),
            Box::new(Ty::Struct(vec![
                f("first", Ty::Asset, "the first picture, e.g. original:CockpitA.dll#12008"),
                f("count", Ty::Num, "how many, numbered on from it"),
            ])),
        ),
        "the pictures, from the lowest reading to the highest",
    )
}

/// One animated or stepped instrument picture.
fn art_piece(extra: Vec<Field>) -> Ty {
    let mut fields = vec![
        frames_field(),
        f("size", Ty::Numbers(2), "size in design px (the picture's pixel size)"),
        f("rate", Ty::Num, "frames per second of a picture that animates (10)"),
        f("at", Ty::Numbers(2), "its top left corner on the cockpit picture (centred on its instrument)"),
        f("random", Ty::Bool, "one of the frames, drawn by lot, instead of all in turn (no)"),
    ];
    fields.extend(extra);
    Ty::Struct(fields)
}

/// `art:` of a cockpit.
fn cockpit_art() -> Ty {
    let plain = |name, doc| f(name, art_piece(vec![]), doc);
    let number_at = f("number_at", Ty::Numbers(2), "where the speed is printed: fractions of the rectangle");
    Ty::Struct(vec![
        plain("radar_front", "the turning sweep of the front scope"),
        plain("radar_rear", "the turning sweep of the rear scope"),
        plain("gauges", "a dial from empty to full, used by gauge1..gauge4"),
        f("speed", art_piece(vec![number_at]), "the speedometer: needle left (reverse) to right (forward)"),
        f(
            "shields",
            Ty::Struct(vec![
                plain("shields_fore", "fore shield arc, from gone to full"),
                plain("shields_aft", "aft shield arc"),
                plain("armor_fore", "fore armour arc"),
                plain("armor_aft", "aft armour arc"),
                plain("hull", "the craft in the middle, coloured by hull"),
                f(
                    "struck",
                    Ty::Dict(Box::new(art_piece(vec![]))),
                    "the name of a part above: what it flashes with when it is hit",
                ),
            ]),
            "the ship_status pictures, each centred on the instrument",
        ),
        plain(
            "missile_warning",
            "a missile is homing on the player: blinks `rate` times a second in enemy_lock and link",
        ),
        plain("ecm", "plays in enemy_lock while the ECM is on"),
        plain("link", "in link: one picture per number of guns firing together, one gun first"),
        plain("static", "interference on the radar scopes while a hit is felt (drawn by the engine)"),
        f(
            "broken",
            Ty::Dict(Box::new(art_piece(vec![]))),
            "instrument name: its pictures as it breaks (cockpits.<id>.breaks), one per step",
        ),
        f(
            "failing",
            Ty::Dict(Box::new(art_piece(vec![]))),
            "instrument name: its interference while it fails (flight.cockpit_faults)",
        ),
        f(
            "smashed",
            Ty::Dict(Box::new(art_piece(vec![]))),
            "instrument name: how it looks broken (flight.cockpit_faults): the frames once through, then the last",
        ),
        plain("beam_charge", "the beams' charge bar in beam_charge, from empty to full"),
        f(
            "screen",
            Ty::Struct(vec![
                f("image", Ty::Asset, "drawn behind every MFD page"),
                f("size", Ty::Numbers(2), "its size in design px"),
                f("picture", Ty::Bool, "the target page shows a turning 3D picture of the target"),
            ]),
            "the centre screen (mfd)",
        ),
    ])
}

fn cockpit() -> Ty {
    Ty::Def(vec![
        f("image", Ty::Asset, "2D cockpit art (or none)"),
        f("design", Ty::Numbers(2), "width and height of the instrument coordinate space"),
        f("model", Ty::Asset, "3D cockpit model around the pilot's eye"),
        f("model_offset", Ty::Numbers(3), "metres from the eye: x right, y up, -z ahead"),
        f("model_scale", Ty::Num, "model units to metres"),
        f(
            "overhead",
            Ty::Struct(vec![
                f("model", Ty::Asset, "the console's model, laid out at the design's top edge; offset and scale are the cockpit's"),
                f("rise", Ty::Num, "how far it may rise above that edge on a squarer window, design px (0)"),
                f("tuck", Ty::Num, "how much of its top is above the window while nobody is on the radio, design px (0)"),
                f("slide", Ty::Qty(Unit::Time), "how long it takes to come down or go up (0.4s)"),
            ]),
            "3D cockpits: a second model over the pilot's view, such as a console that hangs from the canopy",
        ),
        f(
            "instruments",
            Ty::Dict(Box::new(Ty::Numbers(4))),
            "instrument name: [x, y, width, height] in the design space",
        ),
        f(
            "anchors",
            Ty::Dict(Box::new(Ty::Struct(vec![
                f("at", Ty::Numbers(3), "anchor point on the cockpit model, metres"),
                f("normal", Ty::Numbers(3), "the surface's outward normal"),
                f("size", Ty::Numbers(2), "width and height on the surface, metres"),
            ]))),
            "3D cockpits: instruments drawn in perspective on the model's surface",
        ),
        f(
            "wide",
            Ty::Struct(vec![
                f("blackout", Ty::Bool, "cover the bands beside the cockpit art (hiding the 3D view there)"),
                f("color", rgb(), "the bands' colour (default black)"),
                f("from", Ty::Num, "design-space y where the bands start: 0 = full height"),
                f("left", Ty::Asset, "extension art stretched over the left band (your own image)"),
                f("right", Ty::Asset, "extension art stretched over the right band (your own image)"),
            ]),
            "wide screens: the side bands beside a narrower cockpit (R-HUD-013)",
        ),
        f(
            "ship_status",
            Ty::Struct(vec![
                f(
                    "rings",
                    Ty::Numbers(3),
                    "radius of each shield band's centre, in lighting order (fractions of the half-size)",
                ),
                f("width", Ty::Num, "band thickness (fraction of the half-size)"),
                f("tilt", Ty::Num, "counter-clockwise rotation of the display in degrees"),
                f("arc", Ty::Num, "degrees each half (fore, aft) spans; 180 = no side gaps"),
                f("craft", Ty::Num, "size of the craft silhouette (fraction of the half-size)"),
                f(
                    "craft_art",
                    Ty::Numbers(4),
                    "where the art paints the craft, [x, y, w, h] design px: redrawn tinted by the hull",
                ),
                f(
                    "show",
                    Ty::Enum(&["shields", "layers"]),
                    "shields: all rings show the shields; layers: shields, armour and hull from outside in",
                ),
            ]),
            "where the ship_status instrument's shield bands lie on the cockpit art",
        ),
        f(
            "gauges",
            Ty::List(Box::new(Ty::Enum(&GaugeValue::WORDS))),
            "what gauge1..gauge4 show, in order (speed, energy, shields, hull)",
        ),
        f(
            "breaks",
            Ty::Dict(Box::new(Ty::List(Box::new(Ty::Qty(Unit::Fraction))))),
            "instrument name: the hull shares at which it takes another step towards broken; after the last nothing can be read on it",
        ),
        f("hide", Ty::List(Box::new(Ty::Name)), "panels not drawn at all, e.g. [power, systems]"),
        f("art", cockpit_art(), "pictures that replace the drawn instruments"),
    ])
}

fn system() -> Ty {
    Ty::Def(vec![
        f(
            "kind",
            Ty::Enum(&[
                "engines",
                "manoeuvring",
                "sensors",
                "shields",
                "hyperdrive",
                "vct",
                "tractor",
                "cloak",
                "ecm",
                "damage_control",
            ]),
            "the built-in effect (defaults to the id)",
        ),
        f("name", Ty::Text, "display name"),
        f("hit_points", Ty::Num, "damage before it stops working"),
        f("power", Ty::Num, "power steps while switched on"),
        f("range", dist(), "tractor hold range, ECM radius, cloak detection range"),
        f("strength", Ty::Num, "tractor pull m/s², ECM/cloak break chance % per second (or per roll: every)"),
        f("every", time(), "cloak and ECM: roll strength once at this interval, not per second"),
        f(
            "strength_per_level",
            Ty::Numbers(2),
            "with every: added per difficulty level, for [the player's side's missiles, all others]",
        ),
        f("lock_factor", Ty::Qty(Unit::Fraction), "how fast sensors lock a ship running it (ECM 50%, else 100%)"),
        f("repair_rate", Ty::Num, "damage control: repair speed multiplier"),
        f("mass", Ty::Num, "kg it adds to the ship (flight.drive)"),
        f("lock_time", time(), "sensors: missile lock time (0 = each missile's lock_time)"),
        f("lock_angle", Ty::Qty(Unit::Angle), "sensors: lock cone half-angle (0 = flight.lock_angle)"),
        f("lock_range", dist(), "sensors: lock range (0 = the missile's reach)"),
        f("drain", Ty::Num, "cloak: energy per second while on, instead of the shield recharge; drops at 0 (0)"),
        f("shields_off", Ty::Bool, "cloak: while on, hits skip the ship's shields"),
        f("no_missiles", Ty::Bool, "cloak: while on, no missile can be fired"),
        f(
            "efficiency",
            Ty::Either(
                Box::new(Ty::Enum(&["standard", "linear", "ignore"])),
                Box::new(Ty::List(Box::new(Ty::Struct(vec![
                    f("below", Ty::Qty(Unit::Fraction), "below this share of its hit points"),
                    f("factor", Ty::Num, "it works at this factor (0..1)"),
                ])))),
            ),
            "how it works when damaged: up to four steps, linear, or ignore (default standard)",
        ),
        f("min_hit_points", Ty::Num, "hits never take it below this; it is never destroyed (0)"),
        f(
            "disables_below",
            Ty::Qty(Unit::Fraction),
            "engines: below this share of hit points the ship is disabled (0 = off)",
        ),
        f("online_at", Ty::Qty(Unit::Fraction), "knocked out, it works again once repaired to this share (25%)"),
    ])
}

/// A mission, with its `random:` choices: each of those is a piece of a mission.
fn mission() -> Ty {
    let mut piece = mission_fields();
    piece.push(f("weight", Ty::Num, "how likely this choice is beside the others (1)"));
    let mut all = mission_fields();
    // (Which battle it is may be drawn; how the player comes to it may not.)
    all.push(super::offers::field());
    all.push(f(
        "random",
        Ty::Dict(Box::new(Ty::List(Box::new(Ty::Def(piece))))),
        "groups of choices, one of each drawn for every battle and merged over the mission: {place: [{…}, {…}], enemy: [{…}, {…}]}",
    ));
    Ty::Def(all)
}

fn mission_fields() -> Vec<Field> {
    let at = || {
        Ty::Struct(vec![
            f("distance", dist(), "from the reference point"),
            f(
                "bearing",
                Ty::Either(Box::new(Ty::Numbers(2)), Box::new(Ty::Enum(&["random"]))),
                "[yaw, pitch] in degrees from straight ahead, or random",
            ),
            f("from", name(), "a role to place it relative to (default: the player's start)"),
            f("each", Ty::Bool, "with from: each member is placed by one member of that role, in turn, not all by their middle"),
            f("spread", dist(), "how far apart the members are (default 120m)"),
            f("portal", name(), "it comes out of the hyperspace portal of this role's station, for as long as that is open"),
            f("hangar", name(), "it comes out of the hangar of this role's ship, instead of the rest"),
            f("docked", name(), "it is moored to this role's ship or station from the start, each member at a free dock point; its behaviour's do: dock state (with that role as its goal) says how long it stays"),
            f(
                "jump_point",
                Ty::Text,
                "it comes by one of the battle's jump points, instead of the rest: random (any), other (any but the player's), nearest (the one nearest to from:), or by its number (from 1) one of the mission's own",
            ),
            f("clear", dist(), "free space kept to every craft already there, hull to hull (default the bigger hull's radius, at least 25m)"),
        ])
    };
    let count = || Ty::Either(Box::new(Ty::Num), Box::new(Ty::Numbers(2)));
    let role = Ty::Struct(vec![
        f(
            "class",
            Ty::Either(Box::new(name()), Box::new(names())),
            "a class id, or a list: each member picks one at random",
        ),
        f("count", count(), "how many: 3, or [min, max]"),
        f("faction", name(), "faction id (default: the class's)"),
        f("ai", Ty::Enum(&["enemy", "wingman", "target", "idle"]), "how it is flown (default enemy)"),
        f("behaviour", name(), "behaviour id instead of the class's"),
        f(
            "personalities",
            Ty::Dict(Box::new(Ty::Num)),
            "behaviours its pilots are drawn from, with weights: {bold: 3, cautious: 1}",
        ),
        f("as_written", Ty::Bool, "its members come in these very classes, never in anything better: (no)"),
        f("in_turn", Ty::Bool, "its members take the classes of the list one after the other, not by lot (no)"),
        f("goal", goal(), "whom the group attacks or guards (roles)"),
        f(
            "inspect",
            Ty::Struct(vec![
                f("range", dist(), "how near the player must stay (400 m)"),
                f("time", time(), "for how long (2 s)"),
                f("line", Ty::Text, "the message when it is done; {name}: the craft"),
                f("disabled", Ty::Bool, "only a disabled craft can be inspected, and it need not be the target (no)"),
            ]),
            "the player can inspect its members: conditions ask inspected(role)",
        ),
        f(
            "yields",
            Ty::Struct(vec![
                f("hull", Ty::Qty(Unit::Fraction), "the hull below which it gives up (50 %)"),
                f("line", Ty::Text, "the message then; {name}: the craft"),
            ]),
            "a member shot down to this gives up: it is disabled for good",
        ),
        f(
            "superweapon",
            super::mission::SuperweaponDef::schema(),
            "at whom its members fire the superweapon: of their class (conditions ask fired(role) and time_to_fire(role))",
        ),
        f(
            "holds_out",
            super::mission::HoldsOutDef::schema(),
            "no shot destroys its members for now; only a superweapon does",
        ),
        f(
            "powers",
            name(),
            "a role further up: one of these stands at.distance from each of its members, which is disabled once it is destroyed",
        ),
        f(
            "part_of",
            name(),
            "a role further up: its members are not new craft but those modules of that role's members whose class is in class:",
        ),
        f("falls", Ty::Condition, "every member is destroyed as soon as this holds, whatever it has left"),
        f("flees", Ty::Bool, "with flight.disabled.flees_after: its members run once they have been disabled often enough (yes)"),
        f("stays_disabled", Ty::Bool, "a disabled member never recovers: for craft the mission wants stopped (no)"),
        f(
            "scuttle",
            Ty::Condition,
            "a disabled member blows itself up while this holds (disabled enemies count as destroyed in it)",
        ),
        f("spare", Ty::Condition, "while it holds the player's wingmen leave its members and their modules alone"),
        f(
            "turns",
            Ty::Struct(vec![
                f("when", Ty::Condition, "when it first holds"),
                f("faction", name(), "the faction (factions.<id>) they count for from then on"),
            ]),
            "its members and their modules change sides",
        ),
        f(
            "change",
            Ty::Struct(vec![
                f("when", Ty::Condition, "when it first holds, also after the mission is decided"),
                f("behaviour", Ty::Name, "the behaviour they fly from then on"),
                f("goal", goal(), "whom they attack or guard from then on"),
            ]),
            "its members take up another behaviour, or go for somebody else",
        ),
        super::mission::orders_field(),
        super::mission::path_field(),
        f("flight", Ty::Bool, "they fly in formation until the enemy is near (the behaviour's tactics:)"),
        f("protect", Ty::Bool, "an objective the player must keep alive"),
        f("priority", Ty::Bool, "what the mission turns on (a grappler, a courier): the radar rings its members"),
        f("state", name(), "model-set state (a construction stage)"),
        f(
            "modules",
            Ty::Dict(Box::new(Ty::Name)),
            "attachment point: the class mounted there, instead of the class's own modules",
        ),
        f("hull", Ty::Qty(Unit::Fraction), "starting hull"),
        f("destroyed_systems", names(), "systems that start destroyed"),
        f("formation", name(), "wingmen and escorts: the formation they fly in (formations.<id>)"),
        f("escort", name(), "escorts: the role whose newest member they fly in formation on (a tug)"),
        f(
            "heading",
            Ty::Numbers(2),
            "which way they face, [yaw, pitch] in degrees as in bearing (default: towards the player's start)",
        ),
        f("speed", Ty::Num, "starting speed, m/s"),
        f("at", at(), "where it enters"),
        f("surprise", Ty::Bool, "the briefing's list of forces keeps quiet about it (no)"),
        f("home", name(), "the role whose ship's hangar it goes back to (do: hangar)"),
        f(
            "aim",
            Ty::Qty(Unit::Fraction),
            "how well it and its turrets shoot, 100 % = without error (the behaviours' skill.aim)",
        ),
        f("arrive", Ty::Condition, "when it enters (default: at the start)"),
        f(
            "delay",
            Ty::Either(Box::new(time()), Box::new(Ty::List(Box::new(time())))),
            "how long after arrive: first held it enters: 20s, or [10s, 40s] for a time drawn by lot",
        ),
    ]);
    vec![
        f("name", Ty::Text, "shown in the launcher (a @key)"),
        f("briefing", Ty::Text, "the briefing text (a @key); {system}, {base}, {enemy} and {raid} are filled in"),
        f("briefing_names", Ty::List(Box::new(Ty::Name)), "what the %s of an original briefing text name, in order"),
        f("order", Ty::Num, "sort key in the launcher"),
        f("cargo", name(), "the role whose cargo containers count: the debrief reports the share still aboard"),
        f("guards", name(), "the role that is the attacked ship's own fighters: the campaign says how many it has"),
        f(
            "prisoners",
            Ty::Bool,
            "containers of the cargo role the enemy tows away hold people: the campaign can rescue them (no)",
        ),
        f("starfield_seed", Ty::Num, "the star field"),
        f("environment", Ty::Name, "the battle environment (environments.<id>; default open space)"),
        f("hazards", super::hazards::schema(), "asteroids, a minefield, a black hole, an ion storm"),
        f("sun", Ty::Numbers(3), "direction of the sun"),
        f(
            "player",
            Ty::Struct(vec![
                f("class", name(), "the player's ship class, or choose"),
                f("position", Ty::Numbers(3), "the player's start"),
                f("ambushed", Ty::Bool, "it starts deep in the battle, not coming out of a jump point (no)"),
            ]),
            "the player's craft",
        ),
        f("roles", Ty::Dict(Box::new(role)), "role name: a group of craft"),
        f(
            "objects",
            Ty::List(Box::new(Ty::Struct(super::mission::ObjectDef::schema()))),
            "single things that are just there: an asteroid, a mine, a cargo pod",
        ),
        f(
            "jump_points",
            Ty::List(Box::new(at())),
            "further ways out (flight.jump_points), besides the one the player comes by and those its travellers make for",
        ),
        f(
            "passenger",
            Ty::Struct(super::mission::PassengerDef::schema()),
            "somebody aboard one craft of a role, whom shuttles of both sides come to fetch",
        ),
        f(
            "boarding",
            Ty::Struct(super::mission::BoardingDef::schema()),
            "ships that enemy craft take over by docking with them, and how they are won back",
        ),
        f(
            "claim",
            Ty::Struct(super::mission::ClaimDef::schema()),
            "a big ship that drifts disabled, and the sides that race to dock with it and bring it home",
        ),
        f(
            "hostile",
            Ty::List(Box::new(names())),
            "pairs of factions that are enemies in this battle, whatever they are elsewhere: [[dominion, raiders]]",
        ),
        f(
            "friendly",
            Ty::List(Box::new(names())),
            "pairs of factions that leave each other alone in this battle: [[guard, raiders]]",
        ),
        f(
            "waves",
            Ty::List(Box::new(Ty::Struct(vec![
                f("role", name(), "the role that gets more craft"),
                f("when", Ty::Condition, "when (once, unless every:)"),
                f("still", Ty::Condition, "with after: called off if this no longer holds before it comes; when: may bring it again"),
                f("count", count(), "how many (default: the role's count)"),
                f("at", at(), "where (default: the role's arrival)"),
                f("every", time(), "comes again this long after it last came, while when holds"),
                f(
                    "after",
                    Ty::Either(Box::new(time()), Box::new(Ty::List(Box::new(time())))),
                    "how long after when: held it comes (0): 45s, or [60s, 90s] for any time between",
                ),
                f("times", Ty::Num, "it comes this many times at most, whenever when: holds (1; with every: no limit)"),
                super::mission::orders_field(),
                super::mission::path_field(),
            ]))),
            "reinforcements",
        ),
        f(
            "objectives",
            Ty::Struct(vec![
                f("win", Ty::Condition, "the player wins when this holds"),
                f("lose", Ty::Condition, "the player loses when this holds (checked first)"),
                f("draw", Ty::Condition, "a draw"),
                f(
                    "secured",
                    Ty::Condition,
                    "once this holds the battle is won, but it goes on until the player leaves or is lost",
                ),
                f("over", Ty::Condition, "with secured: the battle ends when this holds, and no sooner by itself"),
            ]),
            "how the battle ends",
        ),
        f(
            "needs",
            Ty::Struct(vec![
                f("missile", Ty::Name, "a missile (missiles.<id>)"),
                f("text", Ty::Text, "said when nobody carries it (a @key)"),
            ]),
            "in a campaign, what one of the craft sent must carry",
        ),
        f(
            "flagship",
            Ty::Name,
            "in a campaign, the capital ship (base_types.<id>) that takes the first protected role",
        ),
        f("jump_only", Ty::Bool, "the hyperdrive works at a jump point only, also when the battle is decided and no enemy is left (no)"),
        f("recovers_all", Ty::Bool, "after a win every disabled enemy craft is brought home, and none blows up in tow: somebody is there who can fetch them, such as the base itself (no)"),
        f("jump", Ty::Struct(super::mission::JumpDef::schema()), "a second part of the battle, in another place"),
        f("optional", Ty::Dict(Box::new(Ty::Condition)), "optional objectives, reported on the debrief"),
        f("orders", Ty::Text, "the primary objective in a few words, for the briefing (a @key)"),
        f("secondary", super::mission::tasks_schema(), "objectives that are not needed to win, with a reward"),
        f("tertiary", super::mission::tasks_schema(), "what the intelligence service would like, with a reward"),
        f(
            "timer",
            Ty::Struct(vec![
                f("after", time(), "battle time"),
                f("then", Ty::Enum(&["win", "lose", "draw", "retreat"]), "the result when it runs out"),
            ]),
            "a time limit",
        ),
        f(
            "outcomes",
            Ty::Dict(Box::new(Ty::List(Box::new(Ty::Text)))),
            "result: actions (score(x), salvage, relation(f, +n), research(t), page(id), craft(hull), one_of(…) …)",
        ),
        f(
            "chatter",
            Ty::List(Box::new(Ty::Struct(vec![
                f("when", Ty::Condition, "said once when this first holds"),
                f("after", Ty::Qty(Unit::Time), "said only once `when` has held for this long; 0"),
                f("line", Ty::Text, "the line (a @key)"),
                f("voice", Ty::Asset, "a radio clip spoken with the line"),
                f("speaker", name(), "who says it (voices.<id>): its name and face in the cockpit's display"),
            ]))),
            "radio lines",
        ),
        f(
            "debrief",
            Ty::Dict(Box::new(Ty::Text)),
            "result: debrief text (a @key); {system}, {base}, {corporation} … are filled in",
        ),
        f(
            "debrief_if",
            Ty::List(Box::new(Ty::Struct(vec![
                f("result", Ty::Enum(&super::mission::RESULTS), "the result it is about"),
                f("when", Ty::Condition, "asked when the battle ends"),
                f("text", Ty::Text, "what is said then instead of debrief: (a @key)"),
            ]))),
            "other debriefs for the same result: the first whose condition holds",
        ),
        f(
            "debrief_names",
            Ty::Dict(Box::new(Ty::List(Box::new(Ty::Name)))),
            "result: what the %s of an original debrief text name, in order",
        ),
        f(
            "cutscene",
            Ty::Struct(vec![
                f("before", name(), "plays ahead of the battle"),
                f("win", name(), "plays when the battle is won, ahead of the debriefing"),
                f("lose", name(), "when it is lost"),
                f("draw", name(), "when it ends in a draw"),
                f("retreat", name(), "when the player has left it"),
                f("killed", name(), "when the player's craft was destroyed (lose does not stand in for it)"),
            ]),
            "cutscenes around the battle (cutscenes/<id>), each shown once and skipped with Esc",
        ),
    ]
}

/// `goal:` of a mission role or a scenario object.
fn goal() -> Ty {
    let who = || Ty::Either(Box::new(name()), Box::new(names()));
    Ty::Struct(vec![
        f("attack", who(), "destroy these; turn on a defender only near them (player: the player's craft)"),
        f("guard", who(), "stay with these and meet what comes near them"),
        f(
            "take",
            who(),
            "disable these and leave them to the tugs; tugs fetch them (passenger: whoever has the passenger aboard)",
        ),
        f("to", name(), "with take, tugs: the role they bring them to, instead of jumping out with them"),
        f("destroy_when", Ty::Condition, "with take: once this holds they are to be destroyed after all"),
        f("leash", dist(), "how far from them a fight may drift (default: the behaviour's tactics.leash)"),
        f("respond", dist(), "enemies nearer than this are met (default: tactics.respond)"),
        f("chance", Ty::Qty(Unit::Fraction), "with attack: the chance that a pilot choosing a target takes the goal"),
        f("attackers", Ty::Num, "with attack: no more than this many go for it at a time (0 = none)"),
        f(
            "at_least",
            Ty::Num,
            "with attack: this many stay on it whoever else comes (with chance: the next pilot goes without a roll)",
        ),
        f(
            "near_me",
            dist(),
            "with guard: enemies nearer to the guard than this come first, then those nearest its charge",
        ),
    ])
}

fn behaviour() -> Ty {
    const MANOEUVRES: &[&str] = &[
        "idle",
        "circle",
        "patrol",
        "attack",
        "evade",
        "retreat",
        "turret",
        "tow",
        "escort",
        "travel",
        "mine",
        "stand_off",
        "dock",
        "hangar",
        "hold",
        "path",
    ];
    const DO: &[&str] = &[
        "idle",
        "circle",
        "patrol",
        "attack",
        "evade",
        "retreat",
        "turret",
        "tow",
        "escort",
        "travel",
        "mine",
        "stand_off",
        "dock",
        "hangar",
        "hold",
        "path",
        "script",
    ];
    let state = Ty::Struct(vec![
        f("do", Ty::Enum(DO), "the manoeuvre, or script (a Tier 2 script decides; see call:)"),
        f("call", Ty::Text, "do: script: the function to run, scripts/<file>.ois:<function> (object context)"),
        f("every", time(), "do: script: seconds between runs (0.5 s)"),
        f("fly", Ty::Enum(MANOEUVRES), "do: script: the manoeuvre flown meanwhile (attack)"),
        f("range", dist(), "attack: open fire inside; patrol: radius; turret: reach; mine: trigger distance"),
        f("fire_cone", Ty::Qty(Unit::Angle), "fire when the aim point is within this angle of the nose"),
        f("burst", time(), "seconds of firing"),
        f("pause", time(), "seconds holding fire between bursts"),
        f(
            "duration",
            Ty::Either(Box::new(time()), Box::new(Ty::List(Box::new(time())))),
            "evade: how long; dock: how long it stays alongside, or [3min, 5min] for a time drawn by lot",
        ),
        f("stops", Ty::Num, "dock: how many of the goal's ships it visits, one after the other (1)"),
        f(
            "waits",
            Ty::Bool,
            "dock: with nowhere to dock, or when it is done, it keeps still instead of jumping out; stand_off: it stops once it is near enough (no)",
        ),
        f("ordered", Ty::Bool, "turret: first the enemy its ship has orders to attack, when that is in reach (no)"),
        f("closes", Ty::Bool, "turret: with engines and no goal it makes for its target until its guns reach (no)"),
        f("speed", Ty::Qty(Unit::Fraction), "fraction of top speed"),
        f("missiles", time(), "seconds between missile launches (0 = none)"),
        f("missile_range", dist(), "launch missiles only this close (default 2.5 × range, at least 2 km)"),
        f("jump", Ty::Bool, "retreat: start the hyperdrive"),
        f("jump_beyond", dist(), "retreat: not before it is this far from where it turned to run (0)"),
        f("fighting", Ty::Bool, "retreat: it goes on shooting at whoever is nearest (no)"),
        f("escape", dist(), "tow: haul the prize this far before jumping out (2.5 km)"),
        f(
            "break_time",
            time(),
            "attack: how long a break-off lasts (2s); with reengage_beyond, when the chance starts",
        ),
        f(
            "reengage_beyond",
            dist(),
            "attack: the original's break-off: come round when the target is farther than this (0 = off)",
        ),
        f(
            "reengage_chance",
            Ty::Qty(Unit::Fraction),
            "with reengage_beyond: after break_time, the chance per manoeuvre (25 %)",
        ),
        f("break_manoeuvre", time(), "with reengage_beyond: how long one break-off manoeuvre lasts (2s)"),
        f(
            "break_call",
            Ty::Struct(vec![
                f("chance", Ty::Qty(Unit::Fraction), "the chance of the call (100 %)"),
                f("from_level", Ty::Num, "from this difficulty level index (0)"),
                f("line", Ty::Name, "a voice line of the pilot's voice set"),
                f("text", Ty::Text, "a line for the message display"),
            ]),
            "attack: a radio call on breaking off (never when the target is the player)",
        ),
        f(
            "close",
            Ty::Enum(&["pass", "turn_away", "tail"]),
            "attack: what it does close to the target: fly past (default), turn away before, or stay behind it",
        ),
        f("keep", dist(), "close: tail: the distance it keeps (350m); stand_off: never nearer than this"),
        f(
            "turn_speed",
            Ty::Qty(Unit::Fraction),
            "attack: top speed while the target is over 60 deg off the nose (100 %)",
        ),
        f("come_about", dist(), "attack: a break-off ends beyond this distance (0 = after break_time only)"),
        f("break_off", dist(), "attack: break off closer than this (0 = 120 m + 0.15 × max_speed)"),
        f(
            "lock_cone",
            Ty::Qty(Unit::Angle),
            "attack: the pilot's own missile lock while the aim is within this angle (0 = a full sensor lock)",
        ),
        f("missile_chance", Ty::Qty(Unit::Fraction), "with lock_cone: chance per tick that a ready missile fires"),
        f(
            "aim",
            Ty::Enum(&["engine", "fixed", "gimballed"]),
            "turret: the engine's aim, or the original's fixed or gimballed turret",
        ),
        f("lead_speed", Ty::Num, "gimballed turret: the shot speed its lead assumes, m/s (2000)"),
        f(
            "accuracy",
            Ty::Either(
                Box::new(Ty::Numbers(2)),
                Box::new(Ty::Either(Box::new(Ty::Num), Box::new(Ty::Enum(&["pilot"])))),
            ),
            "fixed turret: accuracy %, a [from, to] band rolled once per turret, or pilot",
        ),
        f("accuracy_factor", Ty::Qty(Unit::Fraction), "with accuracy: pilot, times this (100 %)"),
        f(
            "accuracy_unpiloted",
            Ty::Numbers(2),
            "with accuracy: pilot and no pilot record: a band rolled once ([25, 25])",
        ),
        f("accuracy_minus", Ty::Numbers(2), "fixed turret: a band rolled once and taken off the accuracy ([0, 0])"),
        f("miss", dist(), "fixed turret: largest sideways miss on a failed accuracy roll (20m)"),
        f("miss_beyond", dist(), "fixed turret: no miss closer than this (200m)"),
        f(
            "interval",
            Ty::Either(Box::new(time()), Box::new(Ty::Enum(&["rate_of_fire"]))),
            "turret: seconds between shots (0 = burst and pause), or rate_of_fire",
        ),
        f("interval_jitter", time(), "turret: up to this much more, at random, per shot"),
        f(
            "line_of_sight",
            Ty::Bool,
            "turret: fire only when the 5 km line ahead meets nothing, the target or another side",
        ),
        f("free_fire", Ty::Bool, "turret: shots draw no energy and ignore the mounts' cooldown"),
        f("lock_time", time(), "missile turret: seconds in the arc before the first launch"),
    ]);
    Ty::Def(vec![
        f("start", name(), "the first state"),
        f("vars", names(), "object variables (at most 8): read with var(name), set by scripts with set_var"),
        f("states", Ty::Dict(Box::new(state)), "state name: manoeuvre and parameters"),
        f(
            "transitions",
            Ty::List(Box::new(Ty::Struct(vec![
                f("from", Ty::Text, "state name, or * for any"),
                f("to", name(), "state name"),
                f("when", Ty::Condition, "condition (object context)"),
            ]))),
            "tried in order; the first whose condition holds wins",
        ),
        f(
            "systems",
            Ty::Struct(vec![
                f("cloak", Ty::Condition, "cloak on while this holds, off otherwise"),
                f("ecm", Ty::Condition, "ECM on while this holds, off otherwise"),
                f("shields_first", Ty::Condition, "while this holds, move power to shields"),
                f("beams_first", Ty::Condition, "while this holds (and shields_first does not), move power to beams"),
            ]),
            "when the pilot uses its ship's systems",
        ),
        f(
            "prefer",
            Ty::Dict(Box::new(Ty::Num)),
            "target preferences: player, a kind (fighter, station…), class:<id> or faction:<id> → weight (2 = as if half as far, 0 = never picked by the pilot itself)",
        ),
        f("retreat_when_disarmed", Ty::Struct(vec![
                f("to", name(), "the state to switch to (a retreat with jump: true)"),
                f("every", time(), "roll at most this often (5s)"),
                f("settle", time(), "and at least this long after the last change of state (5s)"),
                f(
                    "rows",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("ranks", Ty::Numbers(2), "the rank band this row is for"),
                        f("bravery", Ty::Num, "times 100 - Bravery"),
                        f("intelligence", Ty::Num, "times 100 - Intelligence"),
                        f("stamina", Ty::Num, "times 100 - Stamina"),
                        f("add", Ty::Num, "plus this (%)"),
                    ]))),
                    "the chance in % by rank",
                ),
                f("clamp", Ty::Numbers(2), "the chance is held to this band (%)"),
                f("no_pilot", Ty::Numbers(2), "a ship with no pilot record rolls its chance in this band ([50, 75])"),
            ]), "jump out by chance when every beam mount is gone"),
        f(
            "tactics",
            Ty::Struct(vec![
                f("respond", dist(), "with a goal: enemies nearer than this are turned on (2km)"),
                f("leash", dist(), "with a goal: how far from its object a fight may drift (3km)"),
                f("break_at", dist(), "in a flight: an enemy nearer than this breaks the formation (2km)"),
                f("rejoin_at", dist(), "in a flight: forms up again with no enemy nearer than this (4km)"),
                f("modules_first", Ty::Bool, "shoot a capital ship's modules off (guns first) before its hull (no)"),
            ]),
            "distances for goals and formations",
        ),
        f("dodge", Ty::Struct(vec![
                f("chance", Ty::Qty(Unit::Fraction), "the chance a hit sets it off (50%)"),
                f("per_level", Ty::Qty(Unit::Fraction), "added per difficulty level (0%)"),
                f("every", time(), "at most this often (0.75s)"),
                f("push", Ty::Numbers(2), "the push in m/s2, rolled in this band ([250, 450])"),
                f("fade", Ty::Num, "how fast the push dies away, per second (1.5)"),
            ]), "when hit, side thrusters throw the ship left, right, up or down while it flies on"),
        f("retreat_on_nova", Ty::Struct(vec![
                f("to", name(), "the state to switch to (a retreat with jump: true)"),
                f("every", time(), "roll at most this often (5s)"),
                f("settle", time(), "and at least this long after the last change of state (5s)"),
                f(
                    "rows",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("ranks", Ty::Numbers(2), "the rank band this row is for"),
                        f("bravery", Ty::Num, "times 100 - Bravery"),
                        f("intelligence", Ty::Num, "times 100 - Intelligence"),
                        f("stamina", Ty::Num, "times 100 - Stamina"),
                        f("add", Ty::Num, "plus this (%)"),
                    ]))),
                    "the chance in % by rank",
                ),
                f("clamp", Ty::Numbers(2), "the chance is held to this band (%)"),
                f("no_pilot", Ty::Numbers(2), "a ship with no pilot record rolls its chance in this band ([50, 75])"),
            ]), "jump out by chance when a Nova bomb goes off"),
        f(
            "skill",
            Ty::Struct(vec![
                f("aim", Ty::Qty(Unit::Fraction), "0 wild … 1 perfect"),
                f("reaction", time(), "seconds between looks at the target"),
                f(
                    "accuracy",
                    Ty::Either(Box::new(Ty::Qty(Unit::Fraction)), Box::new(Ty::Enum(&["pilot"]))),
                    "the original's aim model instead of aim: errs in the lead time by 1 − accuracy; pilot = the pilot's own",
                ),
                f(
                    "pilot_clamp",
                    Ty::Struct(vec![
                        f("below_level", Ty::Num, "below this difficulty level index (2)"),
                        f("own", Ty::Numbers(2), "the player's side's pilots: accuracy band, % ([50, 100])"),
                        f("others", Ty::Numbers(2), "everyone else at level 0, % ([25, 50])"),
                        f("per_level", Ty::Num, "added to others per level (10)"),
                    ]),
                    "accuracy: pilot is held to a band on the easy levels",
                ),
                f("steer", Ty::Enum(&["smooth", "original"]), "how the pilot turns to its aim point (smooth)"),
                f(
                    "fire_mode",
                    Ty::Enum(&["linked", "pilot"]),
                    "pilot: every mount with chance (intelligence + accuracy) / 2 near the aim, else one at a time",
                ),
                f("choose_guns", Ty::Bool, "the pilot changes beams by range: ai_near and ai_far of each beam (no)"),
                f("lead_range", dist(), "beyond this, aim straight at the target without lead (0 = always lead)"),
            ]),
            "how well the pilot flies and shoots",
        ),
    ])
}

fn flight() -> Ty {
    Ty::Def(vec![
        f("model", Ty::Enum(&["newtonian", "assisted"]), "flight model"),
        f("arena_radius", dist(), "ships are halted at this distance from the centre (0 = none)"),
        f("squadron_spacing", dist(), "how far apart a campaign's squadron starts a battle, side by side (90m)"),
        f("boost", Ty::Num, "afterburner speed bonus, m/s"),
        f("cost", Ty::Num, "afterburner energy per second"),
        f("lock_angle", Ty::Qty(Unit::Angle), "missile lock cone half-angle"),
        f("radar_range", dist(), "radar range"),
        f("radar_blip", Ty::Qty(Unit::Fraction), "a contact's size on the scope, as a share of the scope's (4%)"),
        f("hyperspace_time", time(), "hyperdrive countdown"),
        f(
            "radar_colors",
            Ty::Struct(vec![
                f("friendly", rgb(), "the player's own faction"),
                f("hostile", rgb(), "factions at war with the player's"),
                f("neutral", rgb(), "everyone else"),
                f("objective", rgb(), "objects the player must protect (scenario protect: true)"),
                f("missile", rgb(), "missiles in flight"),
                f("marked", rgb(), "the cross-hairs round the craft the player marked"),
            ]),
            "radar and target-marker colours by relation to the player",
        ),
        f(
            "sight",
            Ty::Struct(vec![
                f("dashes", Ty::Num, "dashes in the missile-lock ring; 0 is a solid ring (24)"),
                f("ticks", Ty::Num, "triangles round the ring, pointing in; they light as the lock builds (0)"),
                f("radius", Ty::Num, "the ring's smallest radius, design px; it is otherwise the lock cone (45)"),
                f("max_radius", Ty::Num, "its largest radius, design px, for a wide cone; 0 = no limit (0)"),
                f("aim", rgb(), "the sight's triangles and the lead reticle"),
                f("color", rgb(), "the ring, and what lights while the lock builds"),
                f("locked", rgb(), "the ring once locked"),
                f("on_target", rgb(), "the sight and lead reticle while a shot fired now would hit an enemy (as aim)"),
            ]),
            "the sight and missile-lock ring of the head-up display",
        ),
        f(
            "wing_order",
            Ty::Enum(&super::rules::WingStart::NAMES),
            "what wingmen do until ordered otherwise, and again after evading (fire_at_will)",
        ),
        f(
            "wing",
            Ty::Struct(vec![
                f(
                    "leaders_target",
                    Ty::Enum(&["last", "any", "never"]),
                    "the leader's own target: last = when nothing else is left (last)",
                ),
                f(
                    "spare_disabled",
                    Ty::Either(Box::new(Ty::Bool), Box::new(Ty::Enum(&["all"]))),
                    "leave helpless ships alone: yes = those that can be captured, all = every craft (yes)",
                ),
                f(
                    "help_disable",
                    Ty::Bool,
                    "help the leader disable a ship: disabling beams, else only until its shields are down (yes)",
                ),
                f("hold_shields", Ty::Qty(Unit::Fraction), "that counts as down: a share of the shield bank (15%)"),
                f(
                    "careful",
                    Ty::Bool,
                    "no shot with a friend in the way, no missile that would catch one or be wasted (yes)",
                ),
                f("match_missiles", Ty::Bool, "heavy missiles for big targets, nimble ones for craft (yes)"),
                f("ignore_fights", Ty::Bool, "'ignore my target': fight the others instead of forming up (no)"),
            ]),
            "how wingmen choose and treat their targets",
        ),
        f(
            "taunts",
            Ty::Struct(vec![
                f(
                    "texts",
                    Ty::List(Box::new(Ty::Text)),
                    "what the player can call out, up to ten; the voice line is taunt1, taunt2...",
                ),
                f("answer_chance", Ty::Qty(Unit::Fraction), "the chance that the nearest enemy answers (50%)"),
                f("answer_delay", time(), "the least time before it does (4s)"),
                f("answer_spread", time(), "up to this much later, at random (4s)"),
                f("quiet", time(), "no further answer for this long (15s)"),
            ]),
            "taunts on the radio; they change nothing in the battle",
        ),
        f(
            "bolt_frame",
            Ty::Enum(&["world", "ship"]),
            "world: shots fly straight once fired (physics); ship: they turn with the nose for bolt_carry",
        ),
        f("bolt_carry", time(), "with bolt_frame: ship, how long a shot stays in the ship's frame"),
        f(
            "bolt_inherit",
            Ty::Bool,
            "shots leave with the ship's velocity plus muzzle speed (true) or muzzle speed alone",
        ),
        f("lock_decay", Ty::Bool, "off target, a part-built lock runs down instead of being lost at once (false)"),
        f("lock_hold", Ty::Num, "once locked, the lock cone is this many times wider (1)"),
        f(
            "lighting",
            Ty::Struct(vec![
                f("ambient", Ty::Num, "light everywhere (0.30)"),
                f("sun", Ty::Num, "extra light on faces towards the sun (0.85)"),
                f("rim", Ty::Num, "extra light on edges seen side-on, outlining hulls (0)"),
                f(
                    "distant_dot",
                    Ty::Num,
                    "pixels: smaller ships are drawn as a dot in their radar colour (4; 0 = off)",
                ),
            ]),
            "how ships are lit",
        ),
        f(
            "collision",
            Ty::Struct(vec![
                f("restitution", Ty::Num, "bounciness, 0 (stop together) to 1 (perfect bounce); 0.5"),
                f("spin", Ty::Num, "how strongly the angle of impact spins a ship; 1"),
                f("tumble", time(), "longest time a hard hit leaves the pilot without full control; 2.5s"),
                f("damage", Ty::Num, "damage to each ship per m/s of closing speed; 0.1"),
                f("damage_above", Ty::Num, "slower impacts than this (m/s) do no damage; 10"),
                f("damage_max", Ty::Num, "the most one impact can do; 0 = no limit"),
                f("crash", Ty::Num, "damage per (m/s)^2 of an impact that no shield cushions, shared by the two masses; also breaks systems; 0"),
                f(
                    "shields",
                    Ty::Qty(Unit::Fraction),
                    "the least an impact takes from the struck shield, as a share of a full one; 0",
                ),
            ]),
            "how collisions feel",
        ),
        f(
            "debrief_delay",
            Ty::Qty(Unit::Time),
            "the battle runs on this long after the result before the debrief; 30s",
        ),
        f(
            "take_over",
            Ty::Qty(Unit::Time),
            "this long after the player's craft is lost the player goes on in the next wingman's (without the key: the battle is over)",
        ),
        f(
            "stay_for_enemies",
            Ty::Bool,
            "after the result the battle goes on while enemy craft are left to fight; until then the player leaves by a jump point only (no)",
        ),
        f(
            "jump_points",
            Ty::Struct(super::rules::JumpRules::schema()),
            "craft leave a battle only from jump points (without the key: from anywhere)",
        ),
        f(
            "jump_effect",
            Ty::Struct(super::rules::JumpEffect::schema()),
            "how a craft looks while it jumps out: shells of lightning, fading, a flash (none)",
        ),
        f(
            "docking",
            Ty::Bool,
            "craft that dock are held at each other's dock points and move as one; hangars work (no)",
        ),
        f(
            "disabled",
            Ty::Struct(super::rules::DisabledRules::schema()),
            "what becomes of disabled craft: when they recover, whether they count as beaten, how they look",
        ),
        f(
            "breakdown",
            Ty::Struct(super::rules::DisabledEffect::breakdown_schema()),
            "a craft whose engines ordinary damage has broken is told from one a ray has disabled",
        ),
        f(
            "calls_first",
            Ty::Bool,
            "while a radio or mission message shows, notices of your own instruments wait instead of taking a free row (no)",
        ),
        f(
            "hit_feedback",
            Ty::Struct(super::rules::HitRules::schema()),
            "what a hit does to the pilot's view and instruments (nothing)",
        ),
        f(
            "cockpit_faults",
            Ty::Struct(super::rules::FaultRules::schema()),
            "which instruments fail when a system of the player's craft is struck (none)",
        ),
        f(
            "messages",
            Ty::Struct(super::rules::MessageRules::schema()),
            "received radio messages: the speaker's picture, how long the words stay, the list of messages",
        ),
        f("target_facing", Ty::Bool, "the target screen reads both shield banks and the side towards you (no)"),
        f("formation", Ty::Name, "the formation wingmen fly in when a role names none (formations.<id>; vee)"),
        f(
            "attackers",
            Ty::Struct(vec![
                f("player", Ty::Num, "the most AI pilots on the player"),
                f("other", Ty::Num, "the most on any other ship"),
                f("guns", Ty::Bool, "turrets, batteries and mines count too (yes)"),
            ]),
            "how many AI pilots go for one target at a time (default: no limit)",
        ),
        f("ai", Ty::Struct(super::tuning::AiTuning::schema()), "AI pilots: distances, times and habits"),
        f("missiles", Ty::Struct(super::tuning::MissileTuning::schema()), "launching, luring and missile flight"),
        f("physics", Ty::Struct(super::tuning::PhysicsTuning::schema()), "how craft move and touch"),
        f("finish_own", Ty::Qty(Unit::Fraction), "chance that the nearest mate destroys an AI craft shot helpless (0)"),
        f("formation_gap", Ty::Num, "wingman slots are at least this many x the combined radii from the leader; 3"),
        f("start_throttle", Ty::Qty(Unit::Fraction), "the throttle every ship starts at (0)"),
        f(
            "beams_hit_missiles",
            Ty::Struct(vec![
                f("chance", Ty::Qty(Unit::Fraction), "the chance a bolt through a missile applies its damage (90 %)"),
                f("radius", dist(), "how close a bolt must pass (3m)"),
            ]),
            "beam bolts can strike missiles",
        ),
        f(
            "link_modes",
            Ty::Enum(&["engine", "original"]),
            "original: linked fires every mount of the selected type, and each mount fires on its own timer and energy",
        ),
        f(
            "pilot_grades",
            Ty::Struct(vec![
                f("lookahead", dist(), "obstacle look-ahead with no grade or one not listed (250m)"),
                f(
                    "grades",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("lookahead", dist(), "how far ahead along its course the pilot looks for obstacles"),
                        f("sprint", Ty::Bool, "sprints at long range (true)"),
                        f("psionics", Ty::Numbers(2), "[from, to]: psionics of a pilot without a record (50)"),
                    ]))),
                    "per grade, from 0",
                ),
                f(
                    "sprint",
                    Ty::Struct(vec![
                        f("beyond", dist(), "sprint when the target is farther than this (3km)"),
                        f("throttle", Ty::Qty(Unit::Fraction), "AI throttle while sprinting (106.25 %)"),
                        f("from_level", Ty::Num, "from this difficulty level index every pilot sprints (never)"),
                    ]),
                    "the long-range sprint",
                ),
            ]),
            "AI pilot grades: obstacle look-ahead and the sprint (with the original's AI rules)",
        ),
        f(
            "drive",
            Ty::Struct(vec![
                f("drag", Ty::Num, "dv/dt = a − drag × v: ships settle at a / drag and coast to rest (2)"),
                f("thrust_scale", Ty::Num, "newtons per kN of thrust at full throttle (1000)"),
                f("power_cost", Ty::Qty(Unit::Fraction), "engine power lost per beam/shield level and system step (0)"),
                f("reverse", Ty::Qty(Unit::Fraction), "reverse thrust as a share of forward (50 %)"),
                f("afterburner", Ty::Qty(Unit::Fraction), "afterburner thrust as a share of full thrust (50 %)"),
                f("shield_mass", Ty::Num, "kilograms a fitted shield adds (0)"),
                f("ai_speed_range", Ty::Numbers(2), "AI drive factors are held to this range ([100, 500])"),
            ]),
            "the original's motion model: thrust, mass and drag for the player, a drive factor for AI ships",
        ),
        f(
            "turning",
            Ty::Struct(vec![
                f("gain", Ty::Num, "stick to turn request per unit of hull rate (0.08)"),
                f("damping", Ty::Num, "response at AngularDamp 0, 1/s (4)"),
                f("damp_step", Ty::Num, "how much each point of AngularDamp slows the response (0.1)"),
                f(
                    "ai_rates",
                    Ty::Struct(vec![
                        f("pitch", Ty::Num, "radians per second (2)"),
                        f("yaw", Ty::Num, "radians per second (2)"),
                        f("roll", Ty::Num, "radians per second (3)"),
                    ]),
                    "AI turn rates for classes without ai_turn",
                ),
            ]),
            "the original's turn model: hull turn rates in its own units, AI at fixed rates",
        ),
    ])
}

fn console_layer() -> Ty {
    Ty::Struct(vec![
        f(
            "colors",
            Ty::Struct(vec![
                f("bg", rgb(), "page background"),
                f("panel", rgb(), "panel background"),
                f("line", rgb(), "borders, and the fill of a pressed button"),
                f("ink", rgb(), "text"),
                f("dim", rgb(), "labels and secondary text"),
                f("hot", rgb(), "values and highlights"),
                f("warn", rgb(), "warnings (amber)"),
                f("danger", rgb(), "danger (red)"),
                f("off", rgb(), "features not fitted"),
            ]),
            "colours (RGB 0..1)",
        ),
        f("font", Ty::Text, "a CSS font list, e.g. \"Futura, 'Avenir Next', sans-serif\""),
        f("corner", Ty::Num, "panel corner radius in pixels"),
    ])
}

fn console_theme() -> Ty {
    Ty::Def(vec![
        f("theme", console_layer(), "the campaign's console theme"),
        f(
            "cockpits",
            Ty::Dict(Box::new(console_layer())),
            "per cockpit id: overrides while flying a craft with that cockpit",
        ),
    ])
}

fn power() -> Ty {
    Ty::Def(vec![
        f("beam_recharge", Ty::List(Box::new(Ty::Num)), "per level A, B, …: fraction of the ship's energy_recharge"),
        f("shield_recharge", Ty::List(Box::new(Ty::Num)), "per level: fraction of the ship's shield_recharge"),
        f("budget", Ty::Num, "power steps shared by both settings and switched-on systems"),
        f(
            "engines",
            Ty::Def(vec![
                f("rated", Ty::Num, "steps left for the engines at which craft fly as their class says"),
                f("speed", Ty::Qty(Unit::Fraction), "how much of a change in engine power the top speed follows"),
                f("thrust", Ty::Qty(Unit::Fraction), "how much of it the acceleration follows"),
                f("least", Ty::Qty(Unit::Fraction), "the least either falls to, as a share of the class's"),
                f("ai", Ty::Bool, "whether it holds for computer pilots too (default no)"),
            ]),
            "what the beams, shields and systems leave drives the engines",
        ),
        f("start_beam", Ty::Num, "starting beam level (0 = A)"),
        f("start_shield", Ty::Num, "starting shield level"),
        f("balance_shift", Ty::Qty(Unit::Fraction), "with balance: shift, how much shield balance shifts capacity"),
        f(
            "balance",
            Ty::Enum(&["shift", "share"]),
            "shift: balance moves shield capacity; share: it sends the recharge to one facing first (the original)",
        ),
        f("energy", Ty::Num, "energy pool of classes without their own energy (500)"),
        f(
            "energy_recharge",
            Ty::Num,
            "pool recharge at the top beam level, per second, for classes without their own (40)",
        ),
        f("shield_energy", Ty::Num, "energy from the pool that each point of recharged shield costs (0)"),
        f("steady_fire", Ty::List(Box::new(Ty::Num)), "the hangar's power report: seconds of fire with every gun from which a craft is well supplied, and below which overtaxed ([6, 3])"),
        f("recharge_while_burning", Ty::Bool, "the energy pool keeps recharging while the afterburner burns (false)"),
    ])
}

fn damage() -> Ty {
    Ty::Def(vec![
        f(
            "system_share",
            Ty::Qty(Unit::Fraction),
            "share of the damage reaching the hull that strikes a system (100 %)",
        ),
        f(
            "system_below",
            Ty::Qty(Unit::Fraction),
            "systems are struck only while the hull is below this share (100 %)",
        ),
        f("system_divert", Ty::Bool, "true: the system share is taken off the hull damage; false: dealt as well"),
        f("spread", Ty::Qty(Unit::Fraction), "each hit does between this share and all of its damage (100 %)"),
        f("armor", Ty::Enum(&["pool", "per_side"]), "one armour pool, or a fore and an aft bank each holding it all"),
        f(
            "difficulty",
            Ty::Struct(vec![
                f("side", Ty::Name, "the faction whose ships use the own_* factors"),
                f(
                    "own_shields",
                    Ty::List(Box::new(Ty::Qty(Unit::Fraction))),
                    "per level, easiest first: that side's shields",
                ),
                f("own_armor", Ty::List(Box::new(Ty::Qty(Unit::Fraction))), "per level: that side's armour"),
                f("other_shields", Ty::List(Box::new(Ty::Qty(Unit::Fraction))), "per level: everyone else's shields"),
                f("other_armor", Ty::List(Box::new(Ty::Qty(Unit::Fraction))), "per level: everyone else's armour"),
                f(
                    "player_hits",
                    Ty::List(Box::new(Ty::Qty(Unit::Fraction))),
                    "per level: beam damage the player's craft deals",
                ),
                f(
                    "hits_on_player",
                    Ty::List(Box::new(Ty::Qty(Unit::Fraction))),
                    "per level: beam damage the player's craft takes",
                ),
            ]),
            "protection and damage factors by difficulty level (a short list gives 100 % for the rest)",
        ),
        f("destroy_below", Ty::Qty(Unit::Fraction), "a system this far below zero is destroyed"),
        f("broken_below", Ty::Qty(Unit::Fraction), "a system below this share of its hit points does not work (0)"),
        f(
            "hull_share",
            Ty::Qty(Unit::Fraction),
            "systems, beam mounts and launchers have at least this share of the craft's hull as hit points (0)",
        ),
        f("rays_destroy", Ty::Bool, "weapons with effect: systems can destroy a system, not only break it (yes)"),
        f("repair_rate", Ty::Num, "default crew repair rate, hit points per second"),
        f(
            "repair_order",
            names(),
            "the whole repair rate goes to the first that needs it: system kinds, hull, beams, launchers, others",
        ),
        f(
            "system_table",
            Ty::Struct(vec![
                f("tries", Ty::Num, "rolls per hit (default 1)"),
                f(
                    "rolls",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("chance", Ty::Qty(Unit::Fraction), "share of the rolls"),
                        f("hit", Ty::Text, "a system kind, beams, launchers, special or none"),
                        f("carry", Ty::Bool, "damage beyond what the system has left goes to the next try"),
                    ]))),
                    "weighted entries; what the chances leave out strikes nothing",
                ),
            ]),
            "the system share is shared out by weighted rolls",
        ),
        f(
            "tachyon_table",
            Ty::Struct(vec![
                f("tries", Ty::Num, "rolls per hit (default 1)"),
                f(
                    "rolls",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("chance", Ty::Qty(Unit::Fraction), "share of the rolls"),
                        f("hit", Ty::Text, "a system kind, beams, launchers, special or none"),
                        f("carry", Ty::Bool, "damage beyond what the system has left goes to the next try"),
                    ]))),
                    "weighted entries; what the chances leave out strikes nothing",
                ),
            ]),
            "what effect: systems beams (the Tachyon Pulser) strike: the same shape as system_table",
        ),
        f(
            "pilot_injury",
            Ty::Struct(vec![
                f("amount", Ty::Numbers(2), "health a hit on the hull takes, [min, max] ([1, 3])"),
                f("collision", Ty::Numbers(2), "health a damaging collision takes ([5, 10]; [0, 0] = none)"),
                f("destroyed", Ty::Numbers(2), "health the loss of the ship takes, escaping it ([0, 0])"),
                f(
                    "health",
                    Ty::Struct(vec![
                        f("base", Ty::Numbers(2), "whole-number range ([5, 15])"),
                        f("per_rank", Ty::Numbers(2), "added per rank, whole-number range ([0, 0])"),
                        f("rank_roll", Ty::List(Box::new(Ty::Num)), "rank thresholds on a 1-100 roll"),
                    ]),
                    "the health of a pilot without a record",
                ),
            ]),
            "pilots get hurt by hull hits and collisions; 0 = unconscious, below 0 = dead",
        ),
        f(
            "mounts",
            Ty::Struct(vec![
                f("half_rate", Ty::Qty(Unit::Fraction), "at or below this share a mount fires at half rate (50 %)"),
                f("no_fire", Ty::Qty(Unit::Fraction), "at or below this share it cannot fire (25 %)"),
            ]),
            "how damaged beam mounts and launchers fire",
        ),
    ])
}

fn campaign() -> Ty {
    Ty::Def(
        vec![
            f("name", Ty::Text, "campaign title"),
            f("difficulty", names(), "difficulty level ids, easiest first"),
            f("default_difficulty", name(), "the level a new game starts at"),
            f("skin", name(), "the skin of the menus and strategy screens (skins.<id>)"),
            f("intro", name(), "the cutscene played before a new campaign (cutscenes/<id>)"),
            f("intro_video", Ty::Asset, "a video played before a new campaign"),
            f(
                "strategy_screen",
                name(),
                "the first of the original-style strategy screens (screens.<id>); none: the testbed layout",
            ),
            f(
                "briefing_screen",
                name(),
                "the screen shown before a campaign battle (screens.<id>); none: straight to it",
            ),
            f(
                "save_screen",
                name(),
                "the screen of the save prompt, its info widget holding the slots (screens.<id>); none: a plain list",
            ),
            f(
                "launch_screen",
                name(),
                "the dialog that chooses the craft of a mission (screens.<id>); none: all that are ready",
            ),
            f("debriefing_screen", name(), "the screen shown after a campaign battle (screens.<id>); none: a notice"),
        ]
        .into_iter()
        .chain(super::front::fields())
        .collect(),
    )
}

/// The top-level sections of a rules file.
pub fn rules_sections() -> Vec<Field> {
    let dict = |t: Ty| Ty::Dict(Box::new(t));
    vec![
        f("factions", dict(faction()), "factions by id"),
        f("beams", dict(beam()), "beam weapons by id"),
        f("missiles", dict(missile()), "missiles by id"),
        f("ships", dict(ship()), "craft by id"),
        f("objects", dict(ship()), "stations and other objects by id (kind defaults to station)"),
        f("systems", dict(system()), "ship systems by id"),
        f("cockpits", dict(cockpit()), "cockpits by id"),
        f("behaviours", dict(behaviour()), "AI behaviours by id"),
        f(
            "orders",
            Ty::Def(super::orders::schema()),
            "which behaviour flies each order of a mission (dock, escape, …) for a class or a kind of craft",
        ),
        f("missions", dict(mission()), "mission types by id"),
        f(
            "voices",
            dict(Ty::Dict(Box::new(Ty::Either(
                Box::new(rgb()),
                Box::new(Ty::Either(Box::new(Ty::List(Box::new(Ty::Asset))), Box::new(Ty::Asset))),
            )))),
            "radio voice sets: line (acknowledge, status, down, engaging, kill, taunt1..., answer): clip or clips; name: the speaker; answers: texts shown with an answer to a taunt; face: a picture or Smacker clip for the cockpit's display; color: of its messages, 0..1",
        ),
        f("environments", dict(super::environment::environment_schema()), "battle environments by id"),
        f("formations", dict(super::formation::formation_schema()), "formations wingmen (and cutscenes) fly in"),
        f("music", dict(super::music::schema()), "interactive music sets"),
        f("skins", dict(super::skin::schema()), "skins for the menus and strategy screens"),
        f("screens", dict(super::screens::schema()), "screen layouts: design space and widget rectangles"),
        f("testbed_layout", super::screens::schema(), "the single-screen strategy layout: where top, map, nav, info and panel go"),
        f("terrains", dict(super::environment::terrain_schema()), "terrains (heightfields) by id"),
        f("modelsets", dict(modelset()), "looks: models, damage textures, states, debris"),
        f("debris", dict(debris()), "debris sets by id"),
        f("effects", dict(effect()), "explosions and other effects by id"),
        f("flight", flight(), "flight model and sensors"),
        f("console", console_theme(), "the tablet console's look: colours, font, corners; per cockpit"),
        f("power", power(), "beam/shield charge settings"),
        f("damage", damage(), "damage to systems and repair"),
        f("sounds", dict(Ty::Asset), "event name: sound (an asset, cue:<Name> from the cue table, or none: silent)"),
        f(
            "audio",
            Ty::Def(vec![f(
                "cue_table",
                Ty::Asset,
                "a table of named sound cues: original:<file>/<section> (the original's soundfx.ini)",
            )]),
            "sound cue table",
        ),
        f("campaign", campaign(), "the campaign ruleset"),
    ]
    .into_iter()
    .chain(super::strategy::sections())
    .collect()
}

/// A rules file (`rules/*.yaml`, `campaign/*.yaml`).
pub fn rules() -> Ty {
    Ty::Struct(rules_sections())
}

/// The definition schema of a rules section (`ships` → the ship definition).
pub fn section(name: &str) -> Option<Ty> {
    let ty = rules_sections().into_iter().find(|fd| fd.name == name)?.ty;
    Some(match ty {
        Ty::Dict(inner) => *inner,
        other => other,
    })
}

/// A scenario file (`scenarios/*.yaml`).
pub fn scenario() -> Ty {
    let object = Ty::Struct(vec![
        f("class", name(), "ship or object id"),
        f("faction", name(), "overrides the class's faction"),
        f("position", Ty::Numbers(3), "metres; -z is ahead of the player's start"),
        f("rotation", Ty::Numbers(3), "yaw, pitch, roll in degrees"),
        f("ai", Ty::Enum(&["wingman", "enemy", "idle", "target"]), "how it is flown"),
        f("leader", name(), "wingmen: object to follow (player = the player)"),
        f("offset", Ty::Numbers(3), "wingmen: formation slot relative to the leader"),
        f("speed", Ty::Num, "starting speed, m/s"),
        f("destroyed_systems", names(), "systems (kinds or ids) that start destroyed"),
        f(
            "broken_down",
            Ty::Bool,
            "stopped by ordinary damage: it burns (flight.breakdown) where one stopped by rays sparks",
        ),
        f("state", name(), "model-set state to show it in (a construction stage such as build_60)"),
        f(
            "protect",
            Ty::Bool,
            "an objective the player must keep alive: marked on the HUD, skipped by nearest-enemy targeting",
        ),
        f("priority", Ty::Bool, "what the battle turns on: ringed on the radar"),
        f("hull", Ty::Qty(Unit::Fraction), "starting hull fraction"),
        f("behaviour", name(), "behaviour id instead of the class's"),
        f("goal", goal(), "whom it attacks or guards (objects)"),
        f(
            "pilot",
            Ty::Struct(vec![
                f("accuracy", Ty::Num, "0–100 (50)"),
                f("intelligence", Ty::Num, "0–100 (50)"),
                f("flying", Ty::Num, "0–100 (50)"),
                f("bravery", Ty::Num, "0–100 (50)"),
                f("stamina", Ty::Num, "0–100 (50)"),
                f("psionics", Ty::Num, "0–100: attacks and defends with psi beams (rolled by the grade)"),
                f("grade", Ty::Num, "the pilot's grade (flight.pilot_grades; default the class's)"),
                f("rank", Ty::Num, "the pilot's rank, 0 upwards (retreat rolls)"),
                f("health", Ty::Num, "the pilot's health (damage.pilot_injury; default rolled)"),
            ]),
            "the AI pilot's record",
        ),
    ]);
    Ty::Struct(vec![
        f("id", name(), "unique scenario id"),
        f("title", Ty::Text, "launcher title"),
        f("description", Ty::Text, "launcher description"),
        f("order", Ty::Num, "launcher sort key (lower first)"),
        f("player", Ty::Text, "ship id, or choose"),
        f("player_position", Ty::Numbers(3), "metres"),
        f("player_rotation", Ty::Numbers(3), "yaw, pitch, roll in degrees"),
        f("player_hull", Ty::Qty(Unit::Fraction), "the hull the player's craft has left at the start (100%)"),
        f(
            "player_faults",
            Ty::Dict(Box::new(Ty::Name)),
            "instrument name: failing or broken, how it is at the start (to see a cockpit's art.failing and art.smashed)",
        ),
        f("sun", Ty::Numbers(3), "direction towards the sun"),
        f("starfield_seed", Ty::Num, "background stars"),
        f("environment", Ty::Name, "the battle environment (environments.<id>; default open space)"),
        f("hazards", super::hazards::schema(), "asteroids, a minefield, a black hole, an ion storm"),
        f("music", Ty::Asset, "music"),
        f("objects", Ty::Dict(Box::new(object)), "placed objects by name"),
        f("nav", Ty::Dict(Box::new(Ty::Struct(vec![f("position", Ty::Numbers(3), "metres")]))), "navigation points"),
    ])
}

/// A text file (`text/<language>/*.yaml`): strings by key, and original language files
/// imported by reference.
pub fn text() -> Ty {
    Ty::Struct(vec![
        f("text", Ty::Dict(Box::new(Ty::Text)), "text key: the string (\"@key\" in rules refers to it)"),
        f(
            "imports",
            Ty::List(Box::new(Ty::Struct(vec![
                f("file", Ty::Asset, "an original language or news file: original:LangFile1.txt"),
                f("prefix", name(), "keys are imported as <prefix>.<KEY> (default orig)"),
            ]))),
            "the original's language files, read from the player's CD",
        ),
    ])
}

/// Every file type's JSON Schema: `(file name, contents)`.
pub fn json_schemas() -> Vec<(&'static str, String)> {
    use super::schema::json_schema;
    vec![
        ("pack.schema.json", json_schema("OpenInterceptor pack manifest (pack.yaml)", &pack())),
        ("rules.schema.json", json_schema("OpenInterceptor rules file (rules/*.yaml, campaign/*.yaml)", &rules())),
        ("scenario.schema.json", json_schema("OpenInterceptor scenario (scenarios/*.yaml)", &scenario())),
        (
            "cutscene.schema.json",
            json_schema("OpenInterceptor cutscene (cutscenes/*.yaml)", &super::cutscene::schema()),
        ),
        ("text.schema.json", json_schema("OpenInterceptor text (text/<language>/*.yaml)", &text())),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::schema::json_schema;

    #[test]
    fn every_schema_builds_and_exports() {
        for (name, ty) in [("pack", pack()), ("rules", rules()), ("scenario", scenario()), ("text", text())] {
            let j = json_schema(name, &ty);
            assert_eq!(j.matches('{').count(), j.matches('}').count(), "{name}");
        }
        assert!(section("ships").is_some() && section("flight").is_some() && section("nope").is_none());
    }
}
