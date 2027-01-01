//! # Words: what the campaign's screens call the two sides
//!
//! The engine's own strategy texts must not assume aliens, or X-COM. Those that name a side
//! are keys of `words:`, with neutral defaults:
//!
//! ```yaml
//! words:
//!   rival_base: Pirate den
//!   freighter_attacked: "Corsairs are after the freighter for {base}"
//! ```
//!
//! A value may be a text key (`@…`), as any other text in the rules. In the sentences the
//! part in braces is replaced ([`fill`]).

use super::schema::{f, Field, Get, Ty};

// One table for the fields, the defaults, the reading and the schema (see `tuning`).
macro_rules! words {
    ($($field:ident: $default:literal, $doc:literal;)*) => {
        /// `words:`, every key optional.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Words { $(#[doc = $doc] pub $field: String,)* }

        impl Default for Words {
            fn default() -> Self {
                Words { $($field: $default.to_string(),)* }
            }
        }

        impl Words {
            /// Reads `words:`; a missing key keeps its default.
            pub fn parse(g: Option<Get>) -> Self {
                let d = Self::default();
                let Some(g) = g else { return d };
                Words { $($field: g.str(stringify!($field)).map_or(d.$field, str::to_string),)* }
            }

            /// Each text with its key, for resolving `@` text keys.
            pub fn texts_mut(&mut self) -> Vec<(&'static str, &mut String)> {
                vec![$((stringify!($field), &mut self.$field),)*]
            }

            /// The keys, for the schema.
            pub fn schema() -> Vec<Field> {
                vec![$(f(stringify!($field), Ty::Text, $doc),)*]
            }
        }
    };
}

words! {
    rival_base: "Enemy base", "a base of the rival's on the map (Enemy base)";
    rival_outpost: "Enemy outpost", "an outpost of the rival's on the map (Enemy outpost)";
    rival_place: "Held by the enemy in the {system} system.", "about the selected place; {system}";
    rival_activity: "Enemy activity", "the title of the report on the rival (Enemy activity)";
    own_activity: "Our activity", "the title of the report on the player's side (Our activity)";
    nothing_seen: "No enemy activity seen", "the rival's report when it is empty";
    base_destroyed: "The enemy base at {system} is destroyed", "message; {system}";
    outpost_destroyed: "The enemy outpost at {system} is destroyed", "message; {system}";
    freighter_attacked: "A freighter bound for {base} is under attack", "notice; {base}";
    alert_title: "Alert", "the title of the box that reports a sighting";
    alert_text: "Enemy craft detected! Orders?", "what it says; `~` starts a new line; {foe} is whose craft they are";
    second_call: "The call comes a second time, and it will not come again.", "the card of a chapter offered once more (`retry`)";
    launch_mission: "Launch mission", "its button that chooses craft against the contact";
    centre_on_site: "Centre on it", "its button that shows the contact in the middle of the map";
    alert_slow: "OK (slowest)", "its button that drops the clock to the slowest";
    ignore: "Ignore", "its button that lets the contact be";
    orders_title: "Squadron orders", "the title of the box with a squadron's orders";
    squadron: "Squadron %d", "a squadron's name; %d is its number";
    in_range: "%s is within range of the enemy. What are your orders?", "%s is the squadron's name, {foe} whose craft they have met";
    ship_status: "Ship status", "the heading over its craft";
    sound: "Fully functional", "the state of a craft without damage";
    attack: "Attack", "the order to fly the battle it has reached";
    auto_resolve: "Let them fight it out", "the order to settle the battle without the player";
    break_off: "Break off", "the order to let the contact go";
    new_destination: "Select new destination", "the order to choose another target";
    patrol_here: "Patrol here", "the order to stay where it is";
    return_to_base: "Return to base", "the order to fly home";
    return_slow: "Return to base (slowest)", "the same, with the clock dropped to the slowest";
    close: "Close", "closes a box";
    object_title: "Object information", "the title of the box about an object of the map";
    object_headings: "Object|Name|Class|Owner|Description", "its five headings, divided by |";
    new_base_title: "Build new base", "the title of the box while a new base's site is chosen";
    new_base_text: "Choose location for base", "what it says";
    new_base_marked: "Ringed stars can take a base", "what it adds where such stars are marked (maps.<id>.site_colour)";
    new_base_none: "No star can take a base now", "the same while there is none";
    new_base_cost: "Cost: $%s", "the price; %s";
    new_base_funds: "Current funds: $%s", "the money; %s";
    cancel: "Cancel", "closes it";
    lab_none: "Nothing to research", "a research screen's title when no topic is open";
    lab_available: "Available", "a topic no base works on";
    lab_early: "Not understood yet", "a topic that needs others first (research.<id>.early)";
    lab_downloading: "In progress", "a topic some base works on";
    lab_idle: "Nothing in hand", "a base without a topic";
    lab_free: "Room for another topic", "a row for a topic that a laboratory could take up (research_model.topics)";
    lab_waits: "Waits for a laboratory", "a topic in hand whose laboratories are all wrecked";
    lab_amount: "%d units", "an amount of research; %d";
    lab_days: "%d days", "the time left; %d";
    lab_hours: "%d hours", "and its hours; %d";
    lab_minutes: "%d minutes", "and its minutes; %d";
    lab_never: "Never", "the time left where no research is done";
    lab_no_links: "%s has no laboratory", "why a base cannot take a topic; %s";
    lab_link: "Laboratory", "one of a base's laboratories (research_model.links)";
    lab_link_number: " %d: ", "its number, from 0; %d";
    lab_link_rate: "%d units a minute", "and what it does; %d";
    lab_link_idle: "Idle", "or that its base has no topic";
    lab_link_down: "Out of order", "or that it is wrecked";
    lab_link_empty: "Empty", "a place for a further one";
    ask_switch: "", "asked before a topic is left whose progress would be lost, `%s` or {topic}: the topic (empty: not asked)";
    ask_buy: "", "asked before a purchase or production order is placed (empty: not asked)";
    ask_sell: "", "asked before the goods on the form are sold (empty: not asked)";
    ask_dismiss: "", "asked before the pilots on the form are dismissed (empty: not asked)";
    ask_replace: "Replace the current {group} module with %s?", "asked before a module takes the place of another (base_types.replaces); {group}, %s: the new one (empty: not asked)";
    ask_build: "", "asked before a base module is ordered; %s: the module, {cost}, {days}, {base} (empty: not asked)";
    ask_leave_form: "", "asked before a page is left with goods still on its order form (empty: they are dropped)";
    ask_reassign: "", "asked before a pilot leaves their craft for another, `%s`: the craft (empty: not asked)";
    ask_dismantle_base: "", "asked before a base is dismantled, `%s`: the base (empty: a plain question)";
    cannot_remove: "This can be exchanged but not removed", "why an item of a hull's `fixed` slots stays";
    attack_text: "Enemy craft are attacking ", "the alert when raiders engage a place nobody defends; what follows is one of the next three";
    attack_base: "{place}!", "a base; {place} or `%s`";
    attack_outpost: "the outpost at {place}!", "an outpost; {place} or `%s`: its system";
    attack_platform: "a platform at {place}!", "one of its platforms, likewise";
    ask_drop_fit: "", "asked before a saved configuration is deleted (empty: not asked)";
    outpost_place: "%s in the %s system", "a report's value about the chosen outpost: its owner, its system";
    outpost_platforms: "%d active platforms", "its platforms in use";
    outpost_shields: "Shields operating at %d%%", "its shields";
    outpost_hull: "Hull integrity at %d%%", "its hull";
    outpost_staff: "%d technicians on staff", "its people";
    outpost_gone: "The outpost has been destroyed", "in place of its platforms while it is out of use";
    lost_contact: "%s has lost sensor contact with %s!~ ~ORDERS?", "asked when a contact is lost (maps.lose_contacts); %s: the squadron, then the contact";
    reacquired: "%s has been reacquired!~ ~ORDERS?", "the alert when it is found again; %s: the contact";
    last_known: "Last known location", "a button there: fly to where it was last seen";
    part_loaded: "", "said when a missile rack could only be loaded in part (empty: nothing)";
    none_chosen: "Choose at least one craft", "said when a mission is launched without craft";
    finder_bases: "Bases", "the heading over the bases in the quick finder";
    finder_flights: "Squadrons", "and over the squadrons under way";
    freighter_caught: "A freighter bound for {base} was caught: its cargo is lost", "notice; {base}";
}

/// `text` with `{key}` replaced by `value`.
pub fn fill(text: &str, key: &str, value: &str) -> String {
    text.replace(&format!("{{{key}}}"), value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_names_the_sides_and_the_rest_stays_neutral() {
        let doc = crate::formats::yaml::parse("rival_base: Pirate den\n").unwrap();
        let mut w = Words::parse(Some(Get(&doc)));
        assert_eq!((w.rival_base.as_str(), w.rival_outpost.as_str()), ("Pirate den", "Enemy outpost"));
        assert_eq!(fill(&w.base_destroyed, "system", "Vega"), "The enemy base at Vega is destroyed");
        assert_eq!(w.texts_mut().len(), Words::schema().len());
        for (key, text) in Words::default().texts_mut() {
            assert!(!text.contains("lien") && !text.contains("X-COM"), "{key}: {text}");
        }
    }
}
