//! # The front end: main menu and credits (Stage 6.2)
//!
//! A campaign with a strategy layer opens on a main menu instead of the testbed
//! launcher. What it shows is pack data, under `campaign:`:
//!
//! ```yaml
//! campaign:
//!   menu:
//!     title: Perils of the Void          # default: the campaign's name
//!     subtitle: A serial in fourteen chapters
//!     showcase: comet                    # a ship class turning behind the menu
//!     starfield_seed: 31
//!   credits:
//!     video: original:credits.smk        # play this instead of the scroll, or
//!     lines:                             # scroll these (a line starting '#' is a heading)
//!       - "# Story and missions"
//!       - A. Modder
//! ```
//!
//! The engine's own credits are added after a campaign's lines ([`ENGINE_CREDITS`]).

use super::schema::{f, Get, Ty};

/// The main menu's look.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuDef {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub showcase: Option<String>,
    pub starfield_seed: u64,
    /// The screen (`screens.<id>`) that lays it out; `None`: the engine's own menu.
    pub screen: Option<String>,
    /// The screens of the options page and of the simulator's setup; `None`: a list over
    /// the menu, and the engine's own page.
    pub options_screen: Option<String>,
    pub simulator_screen: Option<String>,
    /// The screen of the load page (a dialog: over the menu); `None`: a list over the menu.
    pub load_screen: Option<String>,
}

/// The screens shown while a battle is set up (`campaign.loading`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoadingDef {
    /// One of these is shown (`screens.<id>`); empty: none.
    pub screens: Vec<String>,
    /// For how long before the loading itself, seconds.
    pub time: f32,
}

impl LoadingDef {
    /// Parses `campaign.loading: {screens: [..], time: 1s}`.
    pub fn parse(g: Option<Get>) -> LoadingDef {
        let Some(g) = g else { return LoadingDef::default() };
        let time = g.qty("time", super::schema::Unit::Time).unwrap_or(1.0).clamp(0.0, 30.0);
        LoadingDef { screens: g.list("screens"), time }
    }
}

/// The credits.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CreditsDef {
    pub lines: Vec<String>,
    pub video: Option<String>,
    /// The screen (`screens.<id>`) whose `info` widget the lines roll through; `None`: they
    /// roll over the stars.
    pub screen: Option<String>,
}

/// Lines every credits roll ends with.
pub const ENGINE_CREDITS: [&str; 5] =
    ["# Engine", "OpenInterceptor", "an open, data-driven space-combat engine in Rust", "", "built with macroquad"];

impl MenuDef {
    /// Parses `campaign.menu` (absent: all defaults).
    pub fn parse(g: Option<Get>) -> MenuDef {
        let Some(g) = g else { return MenuDef { starfield_seed: 7, ..Default::default() } };
        MenuDef {
            title: g.str("title").map(str::to_string),
            subtitle: g.str("subtitle").map(str::to_string),
            showcase: g.str("showcase").map(str::to_string),
            starfield_seed: g.num("starfield_seed").unwrap_or(7.0) as u64,
            screen: g.str("screen").map(str::to_string),
            options_screen: g.str("options_screen").map(str::to_string),
            simulator_screen: g.str("simulator_screen").map(str::to_string),
            load_screen: g.str("load_screen").map(str::to_string),
        }
    }
}

impl CreditsDef {
    /// Parses `campaign.credits`.
    pub fn parse(g: Option<Get>) -> CreditsDef {
        let Some(g) = g else { return CreditsDef::default() };
        CreditsDef {
            lines: g
                .node("lines")
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .map(|l| l.as_str().unwrap_or("").to_string())
                .collect(),
            video: g.str("video").map(str::to_string),
            screen: g.str("screen").map(str::to_string),
        }
    }

    /// Every line of the roll: the campaign's, a gap, then the engine's.
    pub fn roll(&self) -> Vec<String> {
        let mut out = self.lines.clone();
        if !out.is_empty() {
            out.extend(["".to_string(), "".to_string()]);
        }
        out.extend(ENGINE_CREDITS.iter().map(|s| s.to_string()));
        out
    }
}

/// The fields `campaign.menu` and `campaign.credits`, for the campaign section's schema.
pub fn fields() -> Vec<super::schema::Field> {
    vec![
        f(
            "loading",
            Ty::Struct(vec![
                f(
                    "screens",
                    Ty::List(Box::new(Ty::Name)),
                    "one of these screens (screens.<id>) is shown while a battle is set up",
                ),
                f("time", Ty::Qty(super::schema::Unit::Time), "how long it is shown before the loading (default 1 s)"),
            ]),
            "the picture shown while a battle is set up",
        ),
        f(
            "menu",
            Ty::Struct(vec![
                f("title", Ty::Text, "the title (default: the campaign's name)"),
                f("subtitle", Ty::Text, "a line under it"),
                f("showcase", Ty::Name, "a ship class turning behind the menu"),
                f("starfield_seed", Ty::Num, "the stars behind it"),
                f("screen", Ty::Name, "the screen (screens.<id>) that lays it out, with title(<item>) buttons"),
                f("options_screen", Ty::Name, "the screen of the options page, with option(<row>) buttons and gauges"),
                f("simulator_screen", Ty::Name, "the screen of the simulator's setup"),
                f("load_screen", Ty::Name, "the screen of the load page; its info widget holds the save slots"),
            ]),
            "the main menu (Stage 6.2)",
        ),
        f(
            "credits",
            Ty::Struct(vec![
                f("video", Ty::Asset, "a credits film, played instead of the scroll"),
                f("screen", Ty::Name, "the screen whose info widget the lines scroll through"),
                f("lines", Ty::List(Box::new(Ty::Text)), "lines to scroll; '# ' starts a heading"),
            ]),
            "the credits",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn menu_and_credits_parse_with_defaults() {
        assert_eq!(MenuDef::parse(None).starfield_seed, 7);
        let n = yaml::parse("title: T\nshowcase: comet\nstarfield_seed: 31\nscreen: title").unwrap();
        let m = MenuDef::parse(Some(Get(&n)));
        assert_eq!((m.title.as_deref(), m.showcase.as_deref(), m.starfield_seed), (Some("T"), Some("comet"), 31));
        assert_eq!(m.screen.as_deref(), Some("title"));
        let n = yaml::parse("load_screen: slots").unwrap();
        assert_eq!(MenuDef::parse(Some(Get(&n))).load_screen.as_deref(), Some("slots"));
        let n = yaml::parse("screen: reel\nlines: ['# Story', A. Modder]").unwrap();
        let c = CreditsDef::parse(Some(Get(&n)));
        assert_eq!(c.screen.as_deref(), Some("reel"));
        let roll = c.roll();
        assert_eq!(&roll[..2], &["# Story".to_string(), "A. Modder".to_string()]);
        assert_eq!(
            roll.last().map(String::as_str),
            Some("built with macroquad"),
            "the engine's credits close the roll"
        );
        assert_eq!(CreditsDef::default().roll().len(), ENGINE_CREDITS.len(), "no gap before the engine's own");
    }
}
