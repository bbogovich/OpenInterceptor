//! The schema of the strategy sections: what `--write-schemas` publishes and what rules
//! files are checked against. One function per group of sections.

use crate::content::schema::{f, Field, Ty, Unit};

/// Every section of the strategy layer proper, in the order the schema lists them.
pub(super) fn sections_core() -> Vec<Field> {
    let mut all = vec![start_field()];
    all.extend(map_fields());
    all.extend(supply_fields());
    all.extend(outpost_and_model_fields());
    all.extend(hardware_fields());
    all.extend(flow_fields());
    all.extend(pilot_fields());
    all.extend(rule_fields());
    all.extend(clock_and_economy_fields());
    all
}

/// A mapping of ids to `t`.
fn dict(t: Ty) -> Ty {
    Ty::Dict(Box::new(t))
}

/// An expression of the condition language.
fn expr() -> Ty {
    Ty::Condition
}

/// A mapping of names to numbers.
fn nums() -> Ty {
    Ty::Dict(Box::new(Ty::Num))
}

/// `start:`.
fn start_field() -> Field {
    f(
        "start",
        Ty::Struct(vec![
            f("date", Ty::Text, "the first day, YYYY-MM-DD"),
            f("money", Ty::Num, "starting money"),
            f("map", Ty::Name, "the map (maps.<id>)"),
            f(
                "bases",
                Ty::List(Box::new(Ty::Struct(vec![
                    f("type", Ty::Name, "base type"),
                    f("system", Ty::Name, "the system it is in"),
                    f("name", Ty::Text, "its name"),
                    f("modules", Ty::List(Box::new(Ty::Name)), "modules beyond the template"),
                ]))),
                "bases the player starts with",
            ),
            f(
                "craft",
                Ty::List(Box::new(Ty::Struct(vec![
                    f("hull", Ty::Name, "hull id"),
                    f("base", Ty::Num, "index into bases"),
                    f("count", Ty::Num, "how many"),
                ]))),
                "craft the player starts with",
            ),
            f("pilots", Ty::Num, "pilots the player starts with"),
            f("research", Ty::List(Box::new(Ty::Name)), "topics already known"),
            f("stock", nums(), "items in stock at the first base"),
            f(
                "clustered",
                Ty::Bool,
                "generated maps: the first system (s0) is among near neighbours in a random half of the map (no)",
            ),
            f("materials", nums(), "logistics: resources and components in the first base's store"),
            f("money_from", Ty::Text, "original:<file>/<key>: starting money from the difficulty level's section"),
        ]),
        "how a new campaign begins (no start: no strategy layer)",
    )
}

/// `maps:` and `star_classes:`.
fn map_fields() -> Vec<Field> {
    vec![
        f(
            "maps",
            dict(Ty::Def(vec![
                f("kind", Ty::Enum(&["fixed", "generated"]), "hand-made or generated"),
                f("system_counts", Ty::Dict(Box::new(Ty::Num)), "generated: system counts and their weights"),
                f(
                    "systems",
                    Ty::Either(
                        Box::new(Ty::Dict(Box::new(Ty::Struct(vec![
                            f("name", Ty::Text, "display name"),
                            f("pos", Ty::Numbers(2), "map position"),
                            f("class", Ty::Name, "star class"),
                            f("hidden", Ty::Bool, "not drawn until found"),
                            f("secret", Ty::Bool, "hidden, and no sensor finds it: only reveal(<system>) does (no)"),
                            f("habitable", Ty::Bool, "people can live here: a colony ship may come (the star class's)"),
                            f("bodies", Ty::List(Box::new(Ty::Text)), "what is on its orbits, from the star out: planet, planet 2 (a picture of its own), belt, none; shown at the map's closest level"),
                            f(
                                "landmarks",
                                Ty::List(Box::new(Ty::Struct(vec![
                                    f("name", Ty::Text, "what it is called"),
                                    f("orbit", Ty::Num, "which orbit it is on, counted from the star (1)"),
                                    f("icon", Ty::Name, "its picture: a name from the star map's icons: (base)"),
                                    f("color", Ty::Numbers(3), "its colour, [r, g, b], 0..1 (white)"),
                                    f("text", Ty::Text, "a sentence for the star's description"),
                                ]))),
                                "places to be seen at the map's closest level and named in the star's description; they do nothing",
                            ),
                            f(
                                "deposits",
                                Ty::Dict(Box::new(Ty::Struct(vec![
                                    f("rate", Ty::Num, "per day, for a mining facility"),
                                    f("reserve", Ty::Text, "how much there is, or unlimited"),
                                    f("body", Ty::Text, "which body (descriptive)"),
                                ]))),
                                "logistics: what can be mined here",
                            ),
                            f("features", Ty::List(Box::new(Ty::Name)), "logistics: tags for research sites"),
                        ])))),
                        Box::new(Ty::Either(Box::new(Ty::Numbers(2)), Box::new(Ty::Num))),
                    ),
                    "fixed: the systems; generated: [min, max] count",
                ),
                f(
                    "lanes",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("between", Ty::List(Box::new(Ty::Name)), "two systems"),
                        f("secret", Ty::Bool, "only the rival flies it, and the player never learns of it (no)"),
                    ]))),
                    "lanes",
                ),
                f("travel", Ty::Enum(&["free", "lanes"]), "straight lines anywhere, or only along lanes"),
                f(
                    "uncharted",
                    Ty::Bool,
                    "the player starts with only the lanes of bases and facilities; probes find the others (no)",
                ),
                f(
                    "box_clicks",
                    Ty::Bool,
                    "one click on a squadron opens its orders, a double click an object's box, and no click moves the map (off)",
                ),
                f("name_list", Ty::Bool, "a click where things of the map overlap lists their names to choose from (no: the nearest)"),
                f("lose_contacts", Ty::Bool, "a contact out of every sensor's reach is lost again; the squadron after it asks for orders (no)"),
                f("base_in_radar", Ty::Bool, "a new base may be built within the radar range of any base or probe of the player's, instead of `base_reach`"),
                f("base_reach", Ty::Num, "how far from a base of the player's a new one may be built (0: anywhere)"),
                f("frontier", Ty::Num, "raids and hidden places keep to systems this near a base (0: anywhere)"),
                f("reach_colour", Ty::List(Box::new(Ty::Num)), "the disc that shows it, RGBA"),
                f("site_colour", Ty::List(Box::new(Ty::Num)), "a ring round each star where a new base can be built, while its site is chosen, RGBA (none)"),
                f("size", Ty::Numbers(2), "generated: width and height, map units"),
                f("names", Ty::List(Box::new(Ty::Text)), "generated: system names to draw from"),
                f("seed", Ty::Num, "generated: a fixed seed (default: new every campaign)"),
                f(
                    "black_holes",
                    Ty::Either(Box::new(Ty::Num), Box::new(Ty::Numbers(2))),
                    "generated: hidden black holes, a number or [min, max]",
                ),
                f("black_hole_spacing", Ty::Num, "generated: black holes picked at random this far apart"),
                f("unit_ly", Ty::Num, "light years per map unit"),
            ])),
            "star maps",
        ),
        f(
            "star_classes",
            dict(Ty::Def(vec![
                f("color", Ty::Numbers(3), "star colour"),
                f("weight", Ty::Num, "relative frequency"),
                f("icon", Ty::Asset, "an image for the star on the map instead of a dot"),
                f("portrait", Ty::Asset, "the system picture of a map's zoom level 2"),
                f("portrait_frames", Ty::Num, "the portrait's animation frames (rows N, N+1, ...)"),
                f("planets", Ty::List(Box::new(Ty::Num)), "generated: planet counts to draw one from at random"),
                f("habitable", Ty::Bool, "its systems have a planet people can live on (no)"),
            ])),
            "star classes",
        ),
    ]
}

/// Goodies, research, shipments, speed by mass, manufacture and salvage.
fn supply_fields() -> Vec<Field> {
    vec![
        f(
            "goodies",
            dict(Ty::Def(vec![
                f("chances", Ty::List(Box::new(Ty::Num)), "per cent by difficulty, Beginner first"),
                f("beginner", Ty::Num, "per cent at Beginner (the original's key)"),
                f("experienced", Ty::Num, "per cent at Experienced"),
                f("veteran", Ty::Num, "per cent at Veteran"),
                f("genius", Ty::Num, "per cent at Genius"),
                f("superhuman", Ty::Num, "per cent at Superhuman"),
            ])),
            "salvage chance tables",
        ),
        f(
            "research",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("size", Ty::Num, "work units"),
                f("requires", expr(), "available when this holds"),
                f("unlocks", Ty::List(Box::new(Ty::Text)), "items.x, hulls.x, modules.x, base_types.x"),
                f(
                    "requires_any",
                    Ty::List(Box::new(Ty::Name)),
                    "any one of these topics (joined to requires: with and)",
                ),
                f("hidden", Ty::Bool, "not offered until an event's discover(<topic>)"),
                f("level", Ty::Num, "the original's Level: the score its completion earns"),
                f(
                    "requires_item",
                    Ty::Either(Box::new(Ty::Name), Box::new(Ty::List(Box::new(Ty::Name)))),
                    "artefact items (any of them): offered once one is recovered, while one is in a base's stores",
                ),
                f(
                    "opened_by_item",
                    Ty::Either(Box::new(Ty::Name), Box::new(Ty::List(Box::new(Ty::Name)))),
                    "items (any of them) that open it whatever it requires, once one is recovered and while one is in stock",
                ),
                f(
                    "unlock_on",
                    Ty::List(Box::new(Ty::Text)),
                    "battle events that open it: destroyed(class), captured(class), won(raid), won(raid#n)",
                ),
                f("complete_on", Ty::List(Box::new(Ty::Text)), "battle events that finish it outright"),
                f(
                    "shows",
                    Ty::Text,
                    "what a 3D view shows for it: a ship or object class or a model set (default: the first hull it unlocks)",
                ),
                f("category", Ty::Text, "the databank heading it is listed under when no entry is about it (General)"),
                f("repeat", Ty::Bool, "it can be studied again and again, and never counts as known (no)"),
                f("slot", Ty::Name, "studied in this one of research_model.slots once it is open, beside the laboratories"),
                f("uses_item", Ty::Bool, "finishing it uses up one of its requires_item (no)"),
                f("do", Ty::List(Box::new(Ty::Text)), "actions when it is finished, as in a story event: intel(table), set_flag, ..."),
                f("requires_all", Ty::List(Box::new(Ty::Name)), "topics that must all be known as well"),
                f("description", Ty::Text, "what the question is: shown while it can be, or is being, studied"),
                f("report", Ty::Text, "what the answer is: for the archive, once it is known (default: description)"),
                f(
                    "early",
                    Ty::Struct(vec![
                        f("when", expr(), "it is listed while this holds, although requires: does not yet"),
                        f("text", Ty::Text, "shown instead of description: what has to be learnt first"),
                    ]),
                    "a topic that can be seen before it can be begun",
                ),
                f("lab", Ty::Name, "logistics: only this facility type may research it"),
                f("site", Ty::Name, "logistics: only at a station on this research site"),
                f("start_cost", nums(), "logistics: materials delivered once to begin"),
            ])),
            "research topics",
        ),
        f(
            "shipments",
            Ty::Struct(vec![
                f("capacity", Ty::Num, "cargo units a freighter holds (100)"),
                f("speed", Ty::Num, "a freighter's map units an hour (135)"),
                f("unload", Ty::Qty(Unit::Time), "unloading time (30 min)"),
                f("refuel", Ty::Qty(Unit::Time), "refuelling time (1 h)"),
                f("replace", Ty::Qty(Unit::Time), "time until a freighter shot down is replaced (0)"),
                f("refund_no_room", Ty::Bool, "goods with no room on arrival go back for their price (off: they wait)"),
                f("lost_score", Ty::Numbers(2), "score for a freighter lost: [player, rival] ([0, 0])"),
            ]),
            "deliveries carried by the outposts' freighters",
        ),
        f("speed_by_mass", Ty::List(Box::new(Ty::Numbers(2))), "[mass bound, map units a second] bands, rising"),
        f(
            "manufacture",
            Ty::Struct(vec![
                f("per_outpost", Ty::Num, "technicians an outpost gives (10)"),
                f("per_opp", Ty::Num, "technicians each of its OPPs adds (10)"),
                f("pay_order", Ty::Bool, "an order is paid whole when placed, the unmade rest refunded on cancelling (off: unit by unit)"),
                f("exclusive", Ty::Bool, "goods and craft with a prod_time are only made, never bought (default false)"),
            ]),
            "production by outpost technicians",
        ),
        f(
            "factory_fit",
            dict(Ty::List(Box::new(Ty::Name))),
            "slot kind: the items new ships are fitted with, best first; the last is what a ship carries with nothing fitted",
        ),
        f(
            "salvage_fits",
            dict(Ty::List(Box::new(Ty::Struct(vec![
                f("item", Ty::Name, "an item the class carries"),
                f("goodies", Ty::Name, "the goodies table giving its chance"),
            ])))),
            "what a destroyed enemy of each class may yield",
        ),
        f(
            "capture_fits",
            dict(Ty::List(Box::new(Ty::Struct(vec![
                f("item", Ty::Name, "an item the class carries"),
                f("goodies", Ty::Name, "the goodies table giving its chance"),
            ])))),
            "what a captured craft of each class yields (the outcome says `capture`)",
        ),
        f(
            "captures",
            Ty::Struct(vec![
                f("always", Ty::Bool, "every battle's prizes are kept, whether its outcome says `capture` or not (no)"),
                f("above", Ty::Qty(Unit::Fraction), "a part comes home when more than this share of it is left (50%)"),
                f("cells", Ty::Name, "the module effect that houses prisoners, one each (without: they need no room)"),
                f("expired", Ty::Text, "the battle's account says this of a prisoner there was no room for"),
                f("expired_many", Ty::Text, "the same of several"),
                f("parts", dict(dict(Ty::Name)), "lists that classes share; beam, missile or system id: the item it becomes"),
                f(
                    "craft",
                    dict(Ty::Struct(vec![
                        f("parts", Ty::Name, "its list in parts"),
                        f("crew", Ty::Name, "the item its pilot becomes, for a topic with uses_item"),
                    ])),
                    "by ship class: what is found in one",
                ),
            ]),
            "what is stripped from a captured craft, and who is found aboard",
        ),
    ]
}

/// `outposts:` and `research_model:`.
fn outpost_and_model_fields() -> Vec<Field> {
    vec![
        f(
            "outposts",
            Ty::Struct(vec![
                f("exchange_rate", Ty::Num, "credits per yield point"),
                f(
                    "owners",
                    Ty::List(Box::new(Ty::Text)),
                    "who owns the outposts: each system has one of these names (or original:<file>/<section>)",
                ),
                f(
                    "exchange_rate_from",
                    Ty::Text,
                    "original:<file>/<key>: the exchange rate from the difficulty level's section",
                ),
                f(
                    "yield_table",
                    Ty::List(Box::new(Ty::List(Box::new(Ty::Num)))),
                    "OPP yield by body class (rows) and richness (columns)",
                ),
                f("start_funding", Ty::Num, "a new outpost's funding (0.75)"),
                f("max_funding", Ty::Num, "funding's ceiling (0.95)"),
                f("min_age", Ty::Qty(Unit::Time), "age before an outpost pays"),
                f("withdraw_below", Ty::Num, "funding below which an outpost withdraws (0.03)"),
                f("withdraw_cost", Ty::Num, "money lost when one withdraws"),
                f("withdraw_score", Ty::Num, "score moved to the aliens when one withdraws"),
                f(
                    "evaluation",
                    Ty::Struct(vec![
                        f("pool_weights", Ty::Numbers(2), "weights of the player's and the aliens' totals"),
                        f("steps", Ty::List(Box::new(Ty::Numbers(2))), "[threshold, step] pairs, thresholds rising"),
                    ]),
                    "the monthly funding drift",
                ),
                f(
                    "growth",
                    Ty::Struct(vec![
                        f(
                            "per_level",
                            Ty::List(Box::new(Ty::Numbers(2))),
                            "[min, max] new outposts by difficulty level",
                        ),
                        f("max_per_month", Ty::Num, "new outposts a month at most"),
                        f("max", Ty::Num, "outposts in all at most"),
                        f(
                            "per_base",
                            Ty::List(Box::new(Ty::Numbers(2))),
                            "by difficulty level: [outposts per base, how far one month may pass that]; none are founded above it (levels past the list: no such limit)",
                        ),
                    ]),
                    "new outposts after a month the player out-scored the aliens",
                ),
                f("sensors", Ty::Num, "how far an outpost's sensors see, in map units (0)"),
                f(
                    "fallen",
                    Ty::Struct(vec![
                        f("outpost", Ty::Qty(Unit::Time), "an outpost"),
                        f("platform", Ty::Qty(Unit::Time), "one of its platforms"),
                    ]),
                    "out of use for this long after it fell",
                ),
                f(
                    "fallen_score",
                    Ty::Struct(vec![
                        f("outpost", Ty::Numbers(2), "an outpost"),
                        f("platform", Ty::Numbers(2), "one of its platforms"),
                    ]),
                    "what losing one scores in its system: [player, rival] (0)",
                ),
                f(
                    "fallen_penalty",
                    Ty::Struct(vec![
                        f("outpost", Ty::Num, "an outpost"),
                        f("platform", Ty::Num, "one of its platforms"),
                    ]),
                    "what losing one takes off the player's score besides (0)",
                ),
                f(
                    "stations",
                    Ty::Struct(
                        ["outpost", "platform"]
                            .map(|k| {
                                let ratings = Ty::Struct(vec![
                                    f("class", Ty::Name, "the ship class whose hull and shields it has"),
                                    f("attack", Ty::Numbers(2), "attack C, drawn from [from, to]"),
                                    f("defence", Ty::Numbers(2), "defence D, likewise"),
                                    f("offence", Ty::Numbers(2), "offence A, likewise"),
                                    f("evasion", Ty::Numbers(2), "evasion B, likewise"),
                                ]);
                                f(k, ratings, "its station")
                            })
                            .into(),
                    ),
                    "what defends them in an off-screen battle (`auto_resolve.undefended`)",
                ),
                f("judged_first", Ty::Bool, "outposts come, go and are re-funded before the month is paid (off)"),
                f("start", Ty::Numbers(2), "[min, max] outposts at the start"),
                f("min_opps", Ty::Num, "OPPs per outpost at least (one per planet otherwise)"),
                f("max_opps", Ty::Num, "OPPs per outpost at most (20)"),
            ]),
            "corporate outposts as campaign objects",
        ),
        f(
            "research_model",
            Ty::Struct(vec![
                f("mode", Ty::Enum(&["download", "labs"]), "how research is described"),
                f("rate", expr(), "work units per hour at one base"),
                f(
                    "notes_limit",
                    Ty::Qty(Unit::Fraction),
                    "the most of a topic that advance(topic, share) can give (90%)",
                ),
                f("links", Ty::Name, "the module group research comes through, listed on a research screen"),
                f("topics", Ty::Num, "how many topics a base can have in hand at once, one of its links each at least (1)"),
                f("switching", Ty::Enum(&["keep_progress", "lose_progress"]), "switching topics"),
                f(
                    "slots",
                    dict(Ty::Struct(vec![
                        f("name", Ty::Text, "display name"),
                        f("requires", expr(), "it can be used once this holds"),
                        f("rate", expr(), "work units per hour at one base"),
                    ])),
                    "places of study beside the laboratories, for the topics that name them (research.<id>.slot)",
                ),
                f(
                    "score_by_level",
                    Ty::List(Box::new(Ty::Num)),
                    "score for a finished topic by its Level (0, 1, 2, 3)",
                ),
            ]),
            "how research progresses",
        ),
    ]
}

/// Items, hulls, base modules and base types.
fn hardware_fields() -> Vec<Field> {
    vec![
        f(
            "items",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f(
                    "kind",
                    Ty::Name,
                    "beam, launcher, missile, armor, shield, engine, sensor, special, probe, mine, goods",
                ),
                f("cost", Ty::Num, "purchase price"),
                f("sell_price", Ty::Num, "sale price"),
                f("sell_floor", Ty::Qty(Unit::Fraction), "with trade.selling: the least it fetches, of the most that making one can cost (none)"),
                f("sold", Ty::List(Box::new(Ty::Text)), "campaign actions that follow each one the player sells"),
                f("prod_time", Ty::Num, "work units to manufacture (0: bought only)"),
                f("components", nums(), "logistics: resources and components a main base makes one from, in place of its cost"),
                f("labour", Ty::Num, "with components: money to make one (0)"),
                f("size", Ty::Num, "storage space"),
                f("requires", expr(), "available when this holds"),
                f("rounds", Ty::Num, "missiles: rounds one missile slot holds"),
                f("protection", Ty::Num, "shield: points per facing; armor: armour points"),
                f("thrust", Ty::Num, "an engine's thrust in battle, kN (the class's own)"),
                f("mass", Ty::Num, "mass it adds when fitted (speed_by_mass)"),
                f("strategic_factor", Ty::Num, "an engine's strategic speed factor"),
                f("endurance", Ty::Qty(Unit::Time), "an engine: how long a craft flies with it (launch.endurance)"),
                f("range", Ty::Num, "an engine: how many systems from its base a craft reaches with it (launch.range)"),
                f("sensors", Ty::Num, "how far a craft under way sees with it, map units (launch.sensors)"),
                f("off_lanes", Ty::Bool, "an engine: a craft with it flies straight, without lanes (no)"),
                f("speed", Ty::Qty(Unit::Fraction), "an engine: in battle its craft is this much faster (0)"),
                f("study", Ty::Bool, "cannot be fitted before the topic that unlocks it is known (no)"),
                f(
                    "shows",
                    Ty::Name,
                    "the 3D model the hangar shows in a socket that carries it: a model set or a ship or object class",
                ),
            ])),
            "equipment and goods",
        ),
        f(
            "hulls",
            dict(Ty::Def(vec![
                f("cost", Ty::Num, "purchase price"),
                f("name", Ty::Text, "what the screens call it, text or @key (its id as words)"),
                f("prod_time", Ty::Num, "work units to manufacture"),
                f("upkeep", Ty::Num, "per month"),
                f("speed", Ty::Num, "map units per hour"),
                f("mass", Ty::Num, "mass, for speed_by_mass (0: speed)"),
                f("slots", nums(), "slot kind: count"),
                f("fixed", Ty::List(Box::new(Ty::Name)), "slot kinds whose item can be exchanged but not taken out"),
                f("sockets", dict(Ty::List(Box::new(Ty::Text))), "ring layouts for a list's sockets: per socket none or '<slot kind> <number>'"),
                f("standard", dict(Ty::List(Box::new(Ty::Name))), "slot kind: the items its hard points carry while nothing of that kind is fitted (shown, not stored)"),
                f("factory", dict(Ty::List(Box::new(Ty::Num))), "slot kind: per hard point of a new ship, which of the available factory_fit items it gets (1 the best, 2 the next, 0 none)"),
                f("range", Ty::Num, "how many systems from its base it reaches by itself, if more than launch.range"),
                f("endurance", Ty::Qty(Unit::Time), "how long it can fly by itself, if more than launch.endurance"),
                f("transport", Ty::Bool, "carries people: own crew, goes along on rescues, never the player's craft (no)"),
                f("grappler", Ty::Bool, "a tug that tows disabled enemies out of a battle: own crew, chosen in the launch dialog besides the fighters, never the player's craft (no)"),
                f("components", nums(), "logistics: resources and components a main base builds one from, in place of its cost"),
                f("labour", Ty::Num, "with components: money to build one (0)"),
                f("requires", expr(), "available when this holds"),
            ])),
            "the strategy side of ship classes",
        ),
        f(
            "base_modules",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("group", Ty::Name, "limits group"),
                f("cost", Ty::Num, "build price"),
                f("build_time", Ty::Qty(Unit::Time), "time to build"),
                f("upgrades", Ty::Name, "the module a base that has one turns into this; the old one works meanwhile"),
                f("upgrade_cost", Ty::Num, "price of that (the difference of the two costs)"),
                f("upgrade_time", Ty::Qty(Unit::Time), "time it takes (build_time)"),
                f("maintenance", Ty::Num, "per month"),
                f(
                    "effects",
                    nums(),
                    "research_rate, production_rate, sensor_range, hangar, quarters (pilots housed), storage (store capacity, item sizes), defence (points: each turns away economy.defence_point of unopposed raids); income is a tag for incomes: formulas (module_count)",
                ),
                f("requires", expr(), "available when this holds"),
                f(
                    "on_destroyed",
                    Ty::List(Box::new(Ty::Enum(&["craft", "pilots", "stock"]))),
                    "lost when a raid wrecks it: craft over the hangar room, pilots over the quarters, stock over the store",
                ),
                f("auto_resolve", crate::content::autoresolve::Weights::schema(), "its part in an auto-resolved battle at its base"),
            ])),
            "base modules",
        ),
        f(
            "base_types",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("cost", Ty::Num, "build price"),
                f("build_time", Ty::Qty(Unit::Time), "time to build"),
                f("max_bases", Ty::Num, "most bases of this type"),
                f("limits", nums(), "group: most modules"),
                f("replaces", Ty::List(Box::new(Ty::Name)), "groups whose new module replaces the old at full price"),
                f("prefer", Ty::List(Box::new(Ty::Name)), "the modules a template's group takes first, best first (then by price)"),
                f(
                    "template",
                    Ty::List(Box::new(Ty::Name)),
                    "modules a new base comes with; a module group gives the best available module of it",
                ),
                f("sensor_range", Ty::Num, "the hub's sensor range, map units"),
                f("hangar", Ty::Num, "craft the hub houses"),
                f("storage_limited", Ty::Bool, "a hub storage of 0 means no room, not no limit (off)"),
                f("storage", Ty::Num, "store capacity of the hub (item sizes; 0 = no limit at this base type)"),
                f("quarters", Ty::Num, "pilots the hub houses"),
                f("placement", expr(), "where a base may be built: a condition over the candidate system (anywhere)"),
                f("price_share", Ty::Num, "a new base costs this share of hub_cost + its template's modules (0: cost)"),
                f("hub_cost", Ty::Num, "the hub's cost, for price_share"),
                f("hull", Ty::Num, "the hub's hull points (0: none)"),
                f(
                    "repair",
                    Ty::Struct(vec![
                        f("per_minute", Ty::Num, "hull points a game minute"),
                        f("min_step", Ty::Num, "at least this many a step"),
                        f("boost", nums(), "module: factor while one works"),
                    ]),
                    "hull repair",
                ),
                f("strike_damage", Ty::Num, "hull points an unopposed strike takes"),
                f("auto_resolve", crate::content::autoresolve::StationDef::schema(), "its station in an auto-resolved battle"),
                f(
                    "view",
                    Ty::Struct(vec![
                        f("class", Ty::Name, "the hub's object class"),
                        f("slots", Ty::List(Box::new(Ty::Name)), "its attachment points, in the order modules fill them"),
                        f("takes", dict(Ty::List(Box::new(Ty::Name))), "attachment point, or a kind of them without the number (dock): the module ids or groups it takes (one not listed takes any); with it, a module is only built where one is free for it"),
                        f("defences", Ty::List(Box::new(Ty::Name)), "the module groups that defend the base (overlay(defences))"),
                        f("defence_marks", dict(Ty::Numbers(3)), "module group: the colour overlay(defences) points it out in, 0..1; with it, only the groups named here (default: all of defences, in red)"),
                        f("modules", dict(Ty::Name), "module id, group or default: the class standing for it"),
                        f("fixed", dict(Ty::Name), "attachment point: the class of a part of the hub itself"),
                        f("fights", Ty::Bool, "a battle over the base has its own modules and damage (capital ships always do)"),
                        f("chosen", Ty::Numbers(3), "colour, 0..1, of a ring round the module chosen in the list (default: no ring)"),
                        f("wire", Ty::Numbers(3), "colour, 0..1, of the wire frame of what is still being built; the finished share is solid (default: whole, in amber)"),
                    ]),
                    "how a screen's 3D view (kind: model) shows a base",
                ),
                f(
                    "capital",
                    Ty::Struct(super::CapitalDef::schema()),
                    "it is a capital ship: a base that moves, bought from a limited offer",
                ),
            ])),
            "base types",
        ),
    ]
}

/// `raids:`, `incomes:` and `expenses:`.
fn flow_fields() -> Vec<Field> {
    vec![
        f(
            "raids",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("mission", Ty::Name, "the battle when it is intercepted"),
                f("faction", Ty::Name, "who flies it"),
                f("every", Ty::Qty(Unit::Time), "time between rolls"),
                f("chance", Ty::Qty(Unit::Fraction), "chance per roll"),
                f("requires", expr(), "only while this holds"),
                f("target", Ty::Enum(&["base", "system"]), "what it heads for"),
                f("sighted", Ty::Text, "what the alert says when it is found (default: words.alert_text)"),
                f(
                    "react_on_detect",
                    Ty::Qty(Unit::Fraction),
                    "chance it turns on the base whose sensors see it (per_level allowed)",
                ),
                f("speed", Ty::Num, "map units per hour"),
                f(
                    "siege",
                    Ty::Name,
                    "the mission flown once it is attacking a facility (default: construction_strikes.mission)",
                ),
                f(
                    "ambush",
                    Ty::Name,
                    "the mission flown once it is attacking a convoy, a survey or a research ship (default: that of logistics)",
                ),
                f(
                    "en_route",
                    Ty::Name,
                    "the mission flown when it is met on its way (with pursuit); mission is then the one at its target",
                ),
                f("strikes", Ty::Bool, "attacks what it reaches unopposed (default yes); no: a courier or supply run"),
                f("stays", Ty::Qty(Unit::Time), "does not fly: it is at one system for this long (a hidden base)"),
                f("at", Ty::Name, "the system it stays at or flies to, or a facility type: one of the systems that have one, and while none has it does not come (any that suits)"),
                f("from", Ty::Name, "the system it sets out from, or a faction or company: one of its places (far away)"),
                f("jumps", Ty::Num, "on a map with lanes: it sets out this many lanes from its target, or from the farthest star there is; not used with from"),
                f("after", crate::content::offers::After::schema(), "whether it comes again once it was here (without this key: whenever its time is)"),
                f("known", Ty::Bool, "the player knows of it at once, whatever the sensors see (no)"),
                f("must_fly", Ty::Bool, "the battle must be flown: no order to let them fight it out (no)"),
                f("transport", Ty::Bool, "craft sent there take a free transport along, as on a rescue (no)"),
                f(
                    "fires",
                    Ty::Name,
                    "a story event that fires when it arrives (it then leaves the map); nobody can go out to meet it",
                ),
                f("capital", Ty::Bool, "it has a capital ship: the map calls it a strike force, not a squadron (no)"),
                f(
                    "jams",
                    Ty::Struct(vec![
                        f("radius", Ty::Num, "how near a base it must be, in map units"),
                        f(
                            "share",
                            Ty::Qty(Unit::Fraction),
                            "the part of the base's research lost (default all; none with links)",
                        ),
                        f("links", Ty::Num, "how many of one base's downlinks (research_model.links) it cuts off"),
                    ]),
                    "disturbs the research of bases near it until it is beaten or leaves",
                ),
                f(
                    "salvage_items",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("item", Ty::Name, "the artefact item"),
                        f("goodies", Ty::Name, "the goodies table giving its chance"),
                    ]))),
                    "artefacts a won battle may recover",
                ),
                f("kinds", Ty::List(Box::new(Ty::Name)), "what each launch may be; a won battle reports kind(<kind>)"),
            ])),
            "enemy flights the campaign launches",
        ),
        f(
            "incomes",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("every", Ty::Qty(Unit::Time), "period"),
                f("amount", expr(), "amount each period"),
                f("when", Ty::Condition, "only paid while this holds (always)"),
            ])),
            "recurring income",
        ),
        f(
            "expenses",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("every", Ty::Qty(Unit::Time), "period"),
                f("amount", expr(), "amount each period"),
                f("when", Ty::Condition, "only paid while this holds (always)"),
            ])),
            "recurring costs (beyond maintenance, upkeep and salaries)",
        ),
    ]
}

/// `pilots:`.
fn pilot_fields() -> Vec<Field> {
    vec![f(
        "pilots",
        Ty::Struct(vec![
            f("stats", Ty::Dict(Box::new(Ty::Numbers(2))), "stat: [min, max]"),
            f("ranks", nums(), "rank: experience needed"),
            f(
                "salary",
                Ty::Either(
                    Box::new(Ty::Num),
                    Box::new(Ty::Struct(vec![
                        f("base", Ty::Num, "per month"),
                        f("rank", Ty::List(Box::new(Ty::Num)), "a year's bonus by rank"),
                        f(
                            "brackets",
                            Ty::Dict(Box::new(Ty::List(Box::new(Ty::Numbers(2))))),
                            "stat: [[from, a year's bonus], ...]",
                        ),
                        f("kills", Ty::List(Box::new(Ty::Numbers(2))), "[[kills from, a year's bonus], ...]"),
                        f(
                            "max_health",
                            Ty::List(Box::new(Ty::Numbers(2))),
                            "[[maximum health from, a year's bonus], ...]",
                        ),
                    ])),
                ),
                "per month: a number, or the original's table (base + bonuses / 12)",
            ),
            f("recruit_fee", Ty::Num, "cost to hire"),
            f("fee_year_less", Ty::Num, "hiring costs the recruit's pay for a year less this, in place of recruit_fee"),
            f("pool_per_outpost", Ty::Num, "candidates per outpost, at most pool, made up as they are hired (0: pool, new each month)"),
            f("pool", Ty::Num, "candidates offered"),
            f("names", Ty::List(Box::new(Ty::Text)), "names to draw from"),
            f("faces", Ty::List(Box::new(Ty::Asset)), "pilots' pictures: the k-th name has the k-th face"),
            f(
                "face_sets",
                Ty::List(Box::new(Ty::Struct(vec![
                    f("names", Ty::List(Box::new(Ty::Text)), "first names"),
                    f("faces", Ty::List(Box::new(Ty::Asset)), "the pictures of pilots with these names"),
                ]))),
                "pictures by first name; a name in no set takes one of faces",
            ),
            f("name", Ty::Text, "a name put together from parts: '{first} {last}'"),
            f(
                "name_parts",
                dict(Ty::List(Box::new(Ty::Text))),
                "part of a name: its list (original:<file>/<section> for a list of the player's data)",
            ),
            f("heal_days", Ty::Num, "days to heal an injury"),
            f(
                "training",
                Ty::Struct(vec![
                    f("gain", Ty::Num, "stat points a day while training (up to each stat's maximum)"),
                    f("cost", Ty::Num, "money a day per pilot training"),
                    f("every", Ty::Qty(Unit::Time), "the original's training: gains come this often"),
                    f("stats", Ty::List(Box::new(Ty::Name)), "with every: the stats that grow"),
                    f("factor", Ty::Num, "with every: trunc(scale_by / 100 x stat x factor + add)"),
                    f("add", Ty::Num, "with every: see factor (1)"),
                    f("scale_by", Ty::Name, "with every: the stat that scales the gain"),
                    f("capacity", Ty::Name, "with every: the base module effect that limits trainees"),
                ]),
                "pilot training",
            ),
            f("survive", Ty::Qty(Unit::Fraction), "chance a pilot shot down survives"),
            f("stat_max", Ty::Num, "the most training or a generator bonus raises a stat to (each range's maximum)"),
            f(
                "generate",
                Ty::Struct(vec![
                    f("rank_roll", Ty::List(Box::new(Ty::Num)), "starting rank: thresholds on a 1-100 roll"),
                    f(
                        "bonus",
                        Ty::Dict(Box::new(Ty::Either(
                            Box::new(Ty::List(Box::new(Ty::Num))),
                            Box::new(Ty::Struct(vec![
                                f("add", Ty::List(Box::new(Ty::Num)), "by rank"),
                                f("times", Ty::Name, "a stat: the bonus x stat / 100, truncated"),
                            ])),
                        ))),
                        "stat: [by rank] or {add: [by rank], times: stat}",
                    ),
                ]),
                "the original's recruit generator: starting rank and rank bonuses",
            ),
            f(
                "promotion",
                Ty::Struct(vec![
                    f(
                        "stats",
                        Ty::Dict(Box::new(Ty::Either(
                            Box::new(Ty::List(Box::new(Ty::Num))),
                            Box::new(Ty::Struct(vec![
                                f("add", Ty::List(Box::new(Ty::Num)), "by the new rank"),
                                f("times", Ty::Name, "a stat: the gain x stat / 100, truncated"),
                            ])),
                        ))),
                        "stat: [by the new rank] or {add: [by the new rank], times: stat}",
                    ),
                    f("health", Ty::Numbers(2), "[from, to]: added to the health and its maximum"),
                ]),
                "every pilot who comes back rises when kill points / missions + missions is above the next rank's figure",
            ),
            f(
                "rescue",
                Ty::Enum(&["chance", "field_held"]),
                "a pilot shot down: survives by the survive chance, or is brought home only from a won battle",
            ),
            f(
                "health",
                Ty::Struct(vec![
                    f(
                        "max",
                        Ty::Struct(vec![
                            f("base", Ty::Numbers(2), "whole-number range"),
                            f("per_rank", Ty::Numbers(2), "added per rank, whole-number range"),
                        ]),
                        "a recruit's maximum health",
                    ),
                    f("per_day", Ty::Num, "healing a day (1)"),
                    f("in_medical", Ty::Num, "healing a day in a medical bay (1)"),
                    f("medical", Ty::Name, "the base module effect: medical bay places"),
                    f("fly_from", Ty::Qty(Unit::Fraction), "grounded below this share of the maximum (100 %)"),
                ]),
                "pilot health: battle injuries, healing and death",
            ),
        ]),
        "pilot rules",
    )]
}

/// Launching, the rival, auto-resolve, damage, scores, evaluations, ids, flags and words.
fn rule_fields() -> Vec<Field> {
    vec![
        f(
            "launch",
            Ty::Struct(vec![
                f("max_craft", Ty::Num, "the most craft one mission takes (default: no limit; the original: 5)"),
                f("max_grapplers", Ty::Num, "the most grapplers (hulls with grappler: yes) that go along besides (3)"),
                f(
                    "choose",
                    Ty::Enum(&["ready", "none"]),
                    "the craft chosen when the launch dialog opens (default: all that are ready)",
                ),
                f("endurance", Ty::Qty(Unit::Time), "how long craft fly before they turn back (default: no limit)"),
                f(
                    "round_trip",
                    Ty::Bool,
                    "craft go only where their endurance takes them there and back, and turn home in time (no)",
                ),
                f(
                    "range",
                    Ty::Num,
                    "how many systems from their base craft can be sent, along the lanes (default: anywhere)",
                ),
                f("empty_speed", Ty::Qty(Unit::Fraction), "the share of their speed they then keep (75 %)"),
                f("sensors", Ty::Num, "how far craft under way see, map units (0: nothing)"),
                f("orders_need", Ty::Text, "the module group their base needs working to give them orders in flight"),
            ]),
            "launching missions, and craft under way",
        ),
        f(
            "pursuit",
            Ty::Struct(vec![
                f("catch", Ty::Qty(Unit::Fraction), "chance that the first meeting on the way is a battle (25 %)"),
                f("chase", Ty::Qty(Unit::Fraction), "chance per hour to catch them after that (5 %)"),
                f("pace", Ty::Qty(Unit::Fraction), "their speed then, of the fastest craft behind them (105 %)"),
                f("alarm", Ty::Qty(Unit::Time), "warn when they are this near their target (1h; 0: not)"),
                f("siege", Ty::Qty(Unit::Time), "how long they stay at a base before they strike (4h)"),
            ]),
            "raiders with a target run for it instead of stopping for whoever meets them",
        ),
        crate::content::escalation::section(),
        f(
            "tempo",
            Ty::Struct(vec![
                f(
                    "months",
                    Ty::List(Box::new(Ty::Num)),
                    "operations in the first month, the second ...; the last number stays (4)",
                ),
                f("gap", Ty::Qty(Unit::Time), "peace after anything that asks for fighters (2d)"),
                f("first", Ty::Qty(Unit::Time), "peace at the start of the campaign (none)"),
                f(
                    "climax",
                    Ty::Struct(vec![
                        f("chance", Ty::Qty(Unit::Fraction), "chance that a month has one (75 %)"),
                        f("days", Ty::Numbers(2), "between which days of the month (22, 28)"),
                        f("raids", Ty::List(Box::new(Ty::Name)), "one of these raids"),
                    ]),
                    "a great attack that ends a month",
                ),
            ]),
            "the enemy plans so many operations a month; a raid's chance is then its weight, and every: is not used",
        ),
        f(
            "ambushes",
            Ty::Struct(vec![
                f("chance", Ty::Qty(Unit::Fraction), "the chance for each hour that a squadron is under way (3%)"),
                f("gap", Ty::Qty(Unit::Time), "how long after one there is no other (3d)"),
                f("clear", Ty::Num, "how far from every system and base they strike, in map units (300)"),
                f("raids", Ty::List(Box::new(Ty::Name)), "who lies in wait: one of these raids whose requires: holds"),
                f("missile_use", Ty::Qty(Unit::Fraction), "how many of their usual missiles wingmen fire there (100%)"),
                f("title", Ty::Text, "the prompt's title"),
                f("text", Ty::Text, "the prompt; {craft}, {enemy} and {place} are filled in"),
            ]),
            "attacks on the player's squadrons between systems, without a contact or a warning",
        ),
        f(
            "hulks",
            Ty::Struct(super::hulks::schema()),
            "capital ships whose engines are shot out stay on the map, and whoever brings a crew first has them",
        ),
        f(
            "veiled",
            Ty::Struct(vec![
                f("faction", Ty::Name, "who has not been seen yet: none of its raids fly"),
                f("until", Ty::Name, "the campaign flag that lifts it for good (set_flag)"),
                f("meanwhile", Ty::Name, "the raid sent in place of its raiders (logistics.response)"),
            ]),
            "a faction that is a secret when the campaign begins",
        ),
        f(
            "production_priorities",
            Ty::Struct(vec![
                f(
                    "levels",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("name", Ty::Text, "the level's name"),
                        f("share", Ty::Qty(Unit::Fraction), "the share of the workers a job at this level asks for"),
                    ]))),
                    "the levels, least first",
                ),
                f("start", Ty::Text, "the level a new job starts at (default: the first)"),
                f(
                    "even_below",
                    Ty::Num,
                    "with fewer jobs than this, those at the starting level split the workers evenly",
                ),
                f("idle_rest", Ty::Bool, "that split as the original does it: two jobs get 50 % and 25 % (no)"),
            ]),
            "how the jobs of a production queue share the workers (default: the first takes all)",
        ),
        f("probes", super::ProbesDef::schema(), "sensors the player sends to a point on the map"),
        f("visitors", super::VisitorsDef::schema(), "craft that come from the edge of the map, look round and leave"),
        f("reports", super::ReportsDef::schema(), "the weekly and monthly reports, the advice and the news"),
        f("colony_ships", super::ColonyShipsDef::schema(), "settlers' ships from Earth, and who attacks them"),
        f("prisoners", super::PrisonersDef::schema(), "people the enemy carries off, and their rescue"),
        f(
            "alien_bases",
            crate::content::aliens::AlienBasesDef::schema(),
            "the rival's bases and outposts, its raid planner and expansion",
        ),
        f(
            "auto_resolve",
            crate::content::autoresolve::AutoResolveDef::schema(),
            "the original's hourly auto-resolve (absent: one roll of odds)",
        ),
        f(
            "craft_damage",
            crate::content::autoresolve::CraftDamage::schema(),
            "battle damage stays on craft and is repaired a day at a time",
        ),
        f("scores", nums(), "mission score names (score(x) in outcomes): points"),
        f("debrief", Ty::Struct(super::debrief::schema()), "what a battle is worth: the debriefing's table and rating"),
        f(
            "evaluations",
            Ty::List(Box::new(Ty::Struct(vec![
                f("rating", Ty::Text, "the month's rating"),
                f("when", Ty::Condition, "when it applies (first match; none: always)"),
                f("do", Ty::List(Box::new(Ty::Text)), "actions: money(-50000), news(...), relation(...)"),
            ]))),
            "the monthly evaluation, first match wins",
        ),
        f(
            "tech_ids",
            Ty::Dict(Box::new(Ty::Name)),
            "the original's numeric tech ids (Prereq1..3, TechRequired) to research ids",
        ),
        f(
            "flags",
            Ty::List(Box::new(Ty::Name)),
            "campaign flags conditions may test with flag(x) (set_flag names are added)",
        ),
        f("words", Ty::Struct(crate::content::words::Words::schema()), "what the strategy texts call the two sides"),
    ]
}

/// `clock:` and `economy:`.
fn clock_and_economy_fields() -> Vec<Field> {
    vec![
        f(
            "clock",
            Ty::Struct(vec![
                f(
                    "speeds",
                    Ty::List(Box::new(Ty::Qty(Unit::Time))),
                    "game time per real second at each speed; 0 is a pause",
                ),
                f("labels", Ty::List(Box::new(Ty::Text)), "what the speed readout shows for each speed"),
                f("on_event", Ty::Num, "the speed (0 = first) an event or alert drops the clock to"),
                f("run", Ty::Num, "the speed the Space key toggles to"),
                f(
                    "notices",
                    Ty::Enum(&["drop", "keep", "ask"]),
                    "what a notice does to the speed: drop to on_event (default), keep it, or ask with two buttons",
                ),
                f(
                    "notice_buttons",
                    Ty::List(Box::new(Ty::Text)),
                    "with ask: the two captions [keep the speed, drop to on_event]",
                ),
                f("calendar_months", Ty::Bool, "months end with the calendar's, not every 30 days (no)"),
                f("first_key", Ty::Num, "the speed the number key 1 picks (default: the one after on_event)"),
                f(
                    "ask_for",
                    Ty::List(Box::new(Ty::Enum(&[
                        "base_built",
                        "module_built",
                        "research_complete",
                        "delivery",
                        "report",
                        "contact",
                        "damage",
                        "transmission",
                        "other",
                    ]))),
                    "with ask: the notice kinds that ask (default: all)",
                ),
                f("notice_titles", dict(Ty::Text), "notice kind: the title of its prompt (default Report)"),
                f(
                    "notice_links",
                    dict(Ty::List(Box::new(Ty::Struct(vec![
                        f("label", Ty::Text, "the button's caption"),
                        f("open", Ty::Name, "the screen it opens (screens.<id>)"),
                    ])))),
                    "notice kind: more buttons on its prompt, each opening a screen",
                ),
            ]),
            "the time controls (default: a pause, then 1 h, 6 h, 1 d and 5 d per second)",
        ),
        f(
            "economy",
            Ty::Struct(vec![
                f("delivery", Ty::Qty(Unit::Time), "time for a purchase to arrive"),
                f("dismantle_sells", Ty::Bool, "a dismantled base's stock and craft are sold with it, its hub brings nothing back, and goods on their way there are refunded (off: they move to the other bases)"),
                f(
                    "dismantle",
                    Ty::Qty(Unit::Fraction),
                    "share of a module's or base's cost refunded when dismantled (50 %)",
                ),
                f("repair", Ty::Qty(Unit::Fraction), "share of a module's cost and build time a repair takes (50 %)"),
                f(
                    "defence_point",
                    Ty::Qty(Unit::Fraction),
                    "share of unopposed raids each point of defence turns away (15 %)",
                ),
                f(
                    "parts_lost",
                    Ty::Bool,
                    "guns, launchers and shields destroyed in battle leave the craft's slots (no)",
                ),
                f(
                    "craft_equipment",
                    Ty::Qty(Unit::Fraction),
                    "share of what it comes fitted with that is added to a new craft's price (0 %)",
                ),
                f("order_limits", Ty::Bool, "a quantity on an order form stops where the money or the room does (no)"),
                f(
                    "craft_sale",
                    Ty::List(Box::new(Ty::Qty(Unit::Fraction))),
                    "what a craft sells for: [share of its hull's cost, share of its equipment's] (not sold)",
                ),
                f("delivery_loss", Ty::Qty(Unit::Fraction), "chance a purchase is lost on the way (0 %)"),
                f("salvage_per_kill", Ty::Num, "money per enemy destroyed when an outcome says salvage"),
                f(
                    "sell_scale",
                    Ty::Num,
                    "multiplies sale prices instead of cost_scale (the original's are in whole dollars: 1)",
                ),
                f(
                    "cost_scale",
                    Ty::Num,
                    "multiplies every cost, price, upkeep and maintenance (the original's are thousands)",
                ),
                f("module_time", Ty::Enum(&["days"]), "modules without build_time take their prod_time in days"),
            ]),
            "economy settings",
        ),
    ]
}
