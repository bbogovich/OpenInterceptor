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
