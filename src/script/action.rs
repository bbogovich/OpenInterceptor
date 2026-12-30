//! # Actions: what a mission outcome (and later an event) does
//!
//! An action is a call written as text: `score(outpost_defended)`, `relation(owner, +8)`,
//! `message(@msg.well_done)`, or a bare name with no arguments (`salvage`). Lists of
//! them are a mission's outcomes:
//!
//! ```yaml
//! outcomes:
//!   win: [score(outpost_defended), salvage, "relation(owner, +8)"]
//! ```
//!
//! Like conditions, actions are checked when the files load: the name must be a known
//! action and every argument the right kind. **Battle** actions (a message on the
//! pilot's display) run in the battle; **campaign** actions (score, money, relations, map
//! changes) are listed on the debrief now and applied by the strategy layer (Stage 4).
//!
//! ## Script hooks
//!
//! One more entry may appear in a mission's or an event's list: `script(<file>:<function>)`
//! hands control to a Tier 2 script ([`super::stmt`]). [`parse_with`] compiles it on the
//! spot against the list's own context (the [`Hooks`] it is given) and keeps the compiled
//! [`super::stmt::Program`] in the [`Action`], so the runtime only has to run it. A
//! script calls the same actions as the list it was called from, checked the same way.

/// What one argument of an action must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    /// A number, optionally signed: `+8`, `-250000`, `1.5`.
    Num,
    /// An id-like name: `outpost_defended`, `owner`.
    Name,
    /// Text: a `@key` or plain words.
    Text,
}

/// Where an action takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// In the battle, when the outcome happens.
    Battle,
    /// On the campaign (applied by the strategy layer; listed on the debrief).
    Campaign,
    /// On the ship whose behaviour runs the script ([`OBJECT_ACTIONS`]).
    Object,
}

/// One known action.
#[derive(Debug, Clone, Copy)]
pub struct ActionDef {
    pub name: &'static str,
    pub args: &'static [ArgKind],
    pub scope: Scope,
    pub doc: &'static str,
}

// Actions both tables have (what a mission learns, an event may reveal just as well).
// `const` items are copied into each table where they are named.
const DISCOVER: ActionDef = ActionDef {
    name: "discover",
    args: &[ArgKind::Name],
    scope: Scope::Campaign,
    doc: "a hidden topic is discovered: it can be researched once its prerequisites are met",
};
const INTEL: ActionDef = ActionDef {
    name: "intel",
    args: &[ArgKind::Name],
    scope: Scope::Campaign,
    doc: "reveal one useful entry of an intelligence table (intelligence.<table>)",
};
const ADVANCE: ActionDef = ActionDef {
    name: "advance",
    args: &[ArgKind::Name, ArgKind::Num],
    scope: Scope::Campaign,
    doc: "notes worth a share (0 to 1) of a research topic; never the last tenth",
};
const REVEAL: ActionDef = ActionDef {
    name: "reveal",
    args: &[ArgKind::Name],
    scope: Scope::Campaign,
    doc: "a hidden system is put on the map",
};
const TRACK: ActionDef = ActionDef {
    name: "track",
    args: &[ArgKind::Name],
    scope: Scope::Campaign,
    doc: "launch a raid's contact now with its course known, however far from any radar",
};

const RECOVER: ActionDef = ActionDef {
    name: "recover",
    args: &[ArgKind::Name, ArgKind::Num],
    scope: Scope::Campaign,
    doc: "so many of an item go into the store of the base the craft came from",
};

const FINISH_RESEARCH: ActionDef = ActionDef {
    name: "finish_research",
    args: &[],
    scope: Scope::Campaign,
    doc: "one of the topics the bases are working on is done at once",
};

const WRECK: ActionDef = ActionDef {
    name: "wreck",
    args: &[ArgKind::Name],
    scope: Scope::Campaign,
    doc: "the science station in this system is destroyed; its owner begins to rebuild it (science)",
};

// What a mission or an event can hand the player (engine addition 10 of the mission editor).
const RESEARCH: ActionDef =
    ActionDef { name: "research", args: &[ArgKind::Name], scope: Scope::Campaign, doc: "a topic becomes known" };
const PAGE: ActionDef = ActionDef {
    name: "page",
    args: &[ArgKind::Name],
    scope: Scope::Campaign,
    doc: "a page of the archive (encyclopaedia.<id>) is opened",
};
const CRAFT: ActionDef = ActionDef {
    name: "craft",
    args: &[ArgKind::Name],
    scope: Scope::Campaign,
    doc: "a craft of this class (hulls.<id>) joins the player, where a hangar has room",
};
const DELIVER: ActionDef = ActionDef {
    name: "deliver",
    args: &[ArgKind::Name],
    scope: Scope::Campaign,
    doc: "a capital ship of this base type joins the player for nothing, unless there is one already",
};
const ONE_OF: ActionDef = ActionDef {
    name: "one_of",
    args: &[ArgKind::Text],
    scope: Scope::Campaign,
    doc: "one of several, drawn by lot: one_of(3: money(5000) | 1: finish_research & set_flag(x) | 1: nothing)",
};

/// The actions a mission outcome may use.
pub static MISSION_ACTIONS: &[ActionDef] = &[
    ActionDef {
        name: "message",
        args: &[ArgKind::Text],
        scope: Scope::Battle,
        doc: "show a line on the message display",
    },
    ActionDef { name: "score", args: &[ArgKind::Name], scope: Scope::Campaign, doc: "add a mission score entry" },
    ActionDef { name: "money", args: &[ArgKind::Num], scope: Scope::Campaign, doc: "add (or take) money" },
    ActionDef {
        name: "relation",
        args: &[ArgKind::Name, ArgKind::Num],
        scope: Scope::Campaign,
        doc: "change a faction's relation",
    },
    ActionDef { name: "salvage", args: &[], scope: Scope::Campaign, doc: "collect salvage from destroyed enemies" },
    ActionDef { name: "capture", args: &[], scope: Scope::Campaign, doc: "keep the craft captured by tractor beam" },
    ActionDef {
        name: "lose",
        args: &[ArgKind::Name],
        scope: Scope::Campaign,
        doc: "the player loses an asset (an outpost, a facility)",
    },
    ActionDef { name: "set_flag", args: &[ArgKind::Name], scope: Scope::Campaign, doc: "set a campaign flag" },
    INTEL,
    ADVANCE,
    DISCOVER,
    REVEAL,
    TRACK,
    RECOVER,
    FINISH_RESEARCH,
    WRECK,
    RESEARCH,
    PAGE,
    CRAFT,
    DELIVER,
    ONE_OF,
    ActionDef { name: "cargo_lost", args: &[], scope: Scope::Campaign, doc: "the convoy's cargo never arrives" },
    ActionDef {
        name: "cargo_captured",
        args: &[],
        scope: Scope::Campaign,
        doc: "the enemy takes the cargo to a supply depot",
    },
    ActionDef {
        name: "script",
        args: &[ArgKind::Text],
        scope: Scope::Battle,
        doc: "run a script function in the battle context: script(scripts/<file>.ois:<function>)",
    },
];

/// The actions a campaign event (and a plan, an ending condition) may use. All of them
/// act on the campaign.
pub static EVENT_ACTIONS: &[ActionDef] = &[
    ActionDef {
        name: "message",
        args: &[ArgKind::Text],
        scope: Scope::Campaign,
        doc: "a message that stops the clock",
    },
    ActionDef {
        name: "transmission",
        args: &[ArgKind::Text],
        scope: Scope::Campaign,
        doc: "an intercepted message: a notice of the kind `transmission` (clock.notice_titles, notice_links)",
    },
    ActionDef { name: "news", args: &[ArgKind::Text], scope: Scope::Campaign, doc: "a news line in the log" },
    ActionDef { name: "video", args: &[ArgKind::Text], scope: Scope::Campaign, doc: "play a video (a Smacker file)" },
    ActionDef {
        name: "play_cutscene",
        args: &[ArgKind::Name],
        scope: Scope::Campaign,
        doc: "play a cutscene (cutscenes/<id>)",
    },
    ActionDef {
        name: "card",
        args: &[ArgKind::Text],
        scope: Scope::Campaign,
        doc: "a full-screen title card (a chapter title): 'Title | text'",
    },
    ActionDef { name: "set_flag", args: &[ArgKind::Name], scope: Scope::Campaign, doc: "set a campaign flag" },
    ActionDef { name: "clear_flag", args: &[ArgKind::Name], scope: Scope::Campaign, doc: "clear a campaign flag" },
    ActionDef { name: "money", args: &[ArgKind::Num], scope: Scope::Campaign, doc: "add (or take) money" },
    ActionDef { name: "score", args: &[ArgKind::Name], scope: Scope::Campaign, doc: "add a score entry" },
    ActionDef {
        name: "relation",
        args: &[ArgKind::Name, ArgKind::Num],
        scope: Scope::Campaign,
        doc: "change a faction's standing with the player",
    },
    RESEARCH,
    PAGE,
    CRAFT,
    ONE_OF,
    DISCOVER,
    INTEL,
    ADVANCE,
    REVEAL,
    TRACK,
    RECOVER,
    FINISH_RESEARCH,
    WRECK,
    ActionDef { name: "mission", args: &[ArgKind::Name], scope: Scope::Campaign, doc: "offer a mission to fly now" },
    ActionDef {
        name: "assignment",
        args: &[ArgKind::Name],
        scope: Scope::Campaign,
        doc: "offer a mission that waits, at the player's base, until it is flown and won",
    },
    DELIVER,
    ActionDef { name: "raid", args: &[ArgKind::Name], scope: Scope::Campaign, doc: "launch a raid's contact now" },
    ActionDef {
        name: "plan",
        args: &[ArgKind::Name, ArgKind::Num],
        scope: Scope::Campaign,
        doc: "add components to a rival plan",
    },
    ActionDef {
        name: "aggression",
        args: &[ArgKind::Num],
        scope: Scope::Campaign,
        doc: "change the rival's aggression",
    },
    ActionDef {
        name: "victory",
        args: &[ArgKind::Name],
        scope: Scope::Campaign,
        doc: "end the campaign in this victory",
    },
    ActionDef {
        name: "defeat",
        args: &[ArgKind::Name],
        scope: Scope::Campaign,
        doc: "end the campaign in this defeat",
    },
    ActionDef {
        name: "script",
        args: &[ArgKind::Text],
        scope: Scope::Campaign,
        doc: "run a script function in the campaign context: script(scripts/<file>.ois:<function>)",
    },
];

/// The actions a behaviour's script (`do: script`) may use: they act on its own ship.
pub static OBJECT_ACTIONS: &[ActionDef] = &[
    ActionDef {
        name: "goto",
        args: &[ArgKind::Name],
        scope: Scope::Object,
        doc: "switch the behaviour to this state (one of its states, checked at load)",
    },
    ActionDef {
        name: "set_var",
        args: &[ArgKind::Name, ArgKind::Num],
        scope: Scope::Object,
        doc: "set an object variable the behaviour declares (vars:); read it with var(name)",
    },
    ActionDef {
        name: "message",
        args: &[ArgKind::Text],
        scope: Scope::Object,
        doc: "a radio line from this ship on the player's message display",
    },
];

/// One choice of a `one_of(…)`: its weight and the actions it does, as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub weight: f32,
    pub actions: Vec<String>,
}

/// Takes the argument of a `one_of(…)` apart: choices separated by `|`, each
/// `weight: action & action`, or `weight: nothing`.
///
/// The separators are characters that no name or number has, which is why a choice may not
/// hold a text (`message`) or a script.
pub fn choices(arg: &str) -> Result<Vec<Choice>, String> {
    let mut all = Vec::new();
    for part in arg.split('|') {
        let (weight, rest) = part.split_once(':').ok_or(format!("one_of: '{}' needs 'weight:'", part.trim()))?;
        let weight: f32 = weight.trim().parse().map_err(|_| format!("one_of: '{}' is not a weight", weight.trim()))?;
        if !(weight.is_finite() && weight > 0.0) {
            return Err("one_of: a weight must be more than 0".into());
        }
        let actions = rest.split('&').map(str::trim).filter(|a| !a.is_empty() && *a != "nothing");
        all.push(Choice { weight, actions: actions.map(str::to_string).collect() });
    }
    Ok(all)
}

/// The argument that [`choices`] reads back.
pub fn write_choices(all: &[Choice]) -> String {
    let one = |c: &Choice| {
        let does = if c.actions.is_empty() { "nothing".to_string() } else { c.actions.join(" & ") };
        format!("{}: {does}", c.weight)
    };
    all.iter().map(one).collect::<Vec<_>>().join(" | ")
}

/// The choice that `roll` (0 to 1) falls on, each as likely as its weight.
pub fn draw(all: &[Choice], roll: f32) -> Option<&Choice> {
    let mut left = roll * all.iter().map(|c| c.weight).sum::<f32>();
    for c in all {
        left -= c.weight;
        if left < 0.0 {
            return Some(c);
        }
    }
    // (Rounding may leave a hair over after the last one.)
    all.last()
}

/// The argument of `text` if it is a `one_of(…)` call.
pub fn one_of_arg(text: &str) -> Option<&str> {
    text.trim().strip_prefix("one_of(")?.strip_suffix(')')
}

/// What a `script(...)` entry in an action list is compiled against: the loaded script
/// files, the list's condition schema (its queries and names) and the name of its
/// context for messages (`"battle"`, `"campaign"`).
pub struct Hooks<'a> {
    /// The loaded script files.
    pub library: &'a super::stmt::Library,
    /// The list's condition schema: the queries and names its scripts may use.
    pub schema: &'a super::Schema,
    /// The context's name, for messages.
    pub context: &'static str,
}

/// A checked action call.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub name: &'static str,
    pub scope: Scope,
    /// The arguments as written (numbers already validated).
    pub args: Vec<String>,
    /// For `script(...)`: the compiled script. An `Arc` (a shared, reference-counted
    /// pointer) because action lists are cloned when they run, and a program is
    /// read-only once compiled: clones share one copy instead of duplicating its tree.
    pub program: Option<std::sync::Arc<super::stmt::Program>>,
}

impl Action {
    /// The call written back out, for the debrief: `relation(owner, +8)`.
    pub fn display(&self) -> String {
        if self.args.is_empty() {
            self.name.to_string()
        } else {
            format!("{}({})", self.name, self.args.join(", "))
        }
    }
}

/// Parses and checks one action call against `table`. A `script(...)` entry is refused:
/// it needs [`parse_with`] and the list's [`Hooks`].
pub fn parse(text: &str, table: &'static [ActionDef]) -> Result<Action, String> {
    parse_with(text, table, None)
}

/// Parses and checks one action call against `table`; a `script(<file>:<function>)`
/// entry is compiled with `hooks` (a load error when `hooks` is `None` or the script does
/// not check in this context).
pub fn parse_with(text: &str, table: &'static [ActionDef], hooks: Option<&Hooks>) -> Result<Action, String> {
    let t = text.trim();
    if let Some(reference) = t.strip_prefix("script(").and_then(|r| r.strip_suffix(')')) {
        let def = table.iter().find(|d| d.name == "script").ok_or("scripts cannot be called from here")?;
        let h = hooks.ok_or("scripts cannot be called from here")?;
        let program = h.library.compile(reference.trim(), h.schema, table, h.context)?;
        return Ok(Action {
            name: def.name,
            scope: def.scope,
            args: vec![reference.trim().to_string()],
            program: Some(std::sync::Arc::new(program)),
        });
    }
    let (name, inner) = match t.find('(') {
        Some(open) => {
            let inner = t[open + 1..].strip_suffix(')').ok_or(format!("'{t}': missing ')'"))?;
            (t[..open].trim(), Some(inner))
        }
        None => (t, None),
    };
    let def = table.iter().find(|d| d.name == name).ok_or_else(|| {
        let known: Vec<&str> = table.iter().map(|d| d.name).collect();
        format!("unknown action '{name}' (known: {})", known.join(", "))
    })?;
    let args: Vec<String> = match inner {
        // A single text argument is the whole text, commas and all: message(Hold on, Guardsman!).
        Some(i) if def.args == [ArgKind::Text] && !i.trim().is_empty() => vec![i.trim().to_string()],
        Some(i) if !i.trim().is_empty() => i.split(',').map(|a| a.trim().to_string()).collect(),
        _ => Vec::new(),
    };
    if args.len() != def.args.len() {
        return Err(format!("{name} takes {} argument(s), not {}", def.args.len(), args.len()));
    }
    for (a, kind) in args.iter().zip(def.args) {
        let ok = match kind {
            ArgKind::Num => a.trim_start_matches('+').parse::<f32>().is_ok(),
            ArgKind::Name => !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            ArgKind::Text => !a.is_empty(),
        };
        if !ok {
            return Err(format!("{name}: '{a}' is not a {kind:?}").to_lowercase());
        }
    }
    if def.name == "script" {
        return Err(format!("'{t}': write script(<file>:<function>), e.g. script(scripts/ending.ois:run)"));
    }
    if def.name == "one_of" {
        // What a choice does is checked like the list it stands in.
        for a in choices(&args[0])?.iter().flat_map(|c| &c.actions) {
            let inner = parse(a, table).map_err(|e| format!("one_of: {e}"))?;
            if matches!(inner.name, "message" | "one_of") {
                return Err(format!("one_of: a choice cannot hold {}", inner.name));
            }
        }
    }
    Ok(Action { name: def.name, scope: def.scope, args, program: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_argument_keeps_its_commas() {
        let a = parse("message(Hold on, Guardsman, they are coming!)", EVENT_ACTIONS).unwrap();
        assert_eq!(a.args, vec!["Hold on, Guardsman, they are coming!"]);
        assert_eq!(parse("relation(cartel, -50)", EVENT_ACTIONS).unwrap().args.len(), 2);
    }

    #[test]
    fn one_of_reads_its_choices_and_draws_by_weight() {
        let a = parse("one_of(3: relation(a, +8) & salvage | 1: nothing)", MISSION_ACTIONS).unwrap();
        assert_eq!(a.scope, Scope::Campaign);
        let all = choices(&a.args[0]).unwrap();
        assert_eq!((all.len(), all[0].actions.len(), all[1].actions.len()), (2, 2, 0));
        assert_eq!(write_choices(&all), a.args[0]);
        assert_eq!(one_of_arg(&a.display()), Some(a.args[0].as_str()));
        // Three of four parts are the first choice's.
        assert_eq!(draw(&all, 0.74).unwrap().weight, 3.0);
        assert_eq!(draw(&all, 0.76).unwrap().weight, 1.0);
        assert_eq!(draw(&all, 1.0).unwrap().weight, 1.0);
        for bad in ["one_of(money(1))", "one_of(0: salvage)", "one_of(1: message(hi))", "one_of(1: fly)"] {
            assert!(parse(bad, MISSION_ACTIONS).is_err(), "{bad}");
        }
        assert!(parse("one_of(1: one_of(1: salvage))", MISSION_ACTIONS).is_err());
    }

    #[test]
    fn actions_parse_and_check() {
        let a = parse("relation(owner, +8)", MISSION_ACTIONS).unwrap();
        assert_eq!((a.name, a.scope, a.display()), ("relation", Scope::Campaign, "relation(owner, +8)".to_string()));
        assert_eq!(parse("salvage", MISSION_ACTIONS).unwrap().args.len(), 0);
        assert_eq!(parse("message(@msg.done)", MISSION_ACTIONS).unwrap().scope, Scope::Battle);
        assert!(parse("relation(owner)", MISSION_ACTIONS).unwrap_err().contains("2 argument"));
        assert!(parse("money(lots)", MISSION_ACTIONS).unwrap_err().contains("num"));
        assert!(parse("teleport(x)", MISSION_ACTIONS).unwrap_err().contains("unknown action"));
        assert!(parse("score(x", MISSION_ACTIONS).is_err());
        assert!(parse("script(scripts/a.ois:f)", MISSION_ACTIONS).unwrap_err().contains("cannot be called"));
        assert!(parse("script(scripts/a.ois:f)", OBJECT_ACTIONS).unwrap_err().contains("cannot be called"));
    }
}
