//! # Skins: the look of the menus and strategy screens (Stage 6.1)
//!
//! A skin is pack data: named colours, an optional nine-slice panel frame (an image cut
//! into corners, edges and a centre so it stretches to any size without distorting its
//! corners), and an optional TrueType font. Screens draw through [`crate::app::ui`],
//! which resolves the campaign's skin once.
//!
//! ```yaml
//! skins:
//!   deco:
//!     colours:
//!       background: [0.05, 0.06, 0.12]
//!       panel: [0.10, 0.11, 0.20, 0.92]   # RGB or RGBA
//!       border: [0.85, 0.70, 0.35]
//!       text: [0.96, 0.91, 0.78]
//!       dim: [0.60, 0.58, 0.52]
//!       accent: [0.85, 0.20, 0.15]
//!       highlight: [0.30, 0.22, 0.10]
//!     panel: {image: textures/ui/deco_panel.png, slice: 24}
//!     font: fonts/serial.ttf
//!     fonts:                          # grid sheet bitmap fonts, by name (RQ-UI-03)
//!       body: {sheet: textures/fonts/body.png, top: 7, wrap_offset: 4}
//! ```
//!
//! **Sheet fonts** are images in the grid layout of [`crate::formats::sheetfont`] (the
//! original's SpritesDLL fonts are such sheets: `sheet: original:SpritesDLL.dll#23010`).
//! A screen widget names one with `font: <name>` and is then placed by the original's
//! anchor rules ([`crate::app::text`]): `top` is how far above the anchor y the glyph
//! tops sit, `wrap_offset` the extra drop of wrapped text, `spacing` extra pixels after
//! each character.
//!
//! The campaign's skin is the one named by `campaign.skin`, else the first defined; a
//! campaign with none gets [`Skin::fallback`].

mod boxes;

pub use boxes::{Answer, Pane, ReportBox, RowLook};

use super::schema::{f, Get, Ty};

/// The colour roles a skin defines.
pub const ROLES: [&str; 7] = ["background", "panel", "border", "text", "dim", "accent", "highlight"];

/// One skin.
#[derive(Debug, Clone, PartialEq)]
pub struct Skin {
    pub id: String,
    /// One RGBA colour per [`ROLES`] entry.
    pub colours: [[f32; 4]; 7],
    /// The nine-slice panel image and the width of its border slices, pixels.
    pub panel: Option<(String, f32)>,
    /// The frame round the control the keyboard or the pad is on (`focus`), an image like
    /// `panel`'s. `None`: an outline.
    pub focus: Option<(String, f32)>,
    /// A TrueType font file.
    pub font: Option<String>,
    /// Grid sheet fonts by name (`fonts.<name>`).
    pub fonts: Vec<SheetFontDef>,
    /// How text buttons look (`text_button`): the original's TextButton. `None`: the
    /// skin's plain buttons.
    pub text_button: Option<TextButtonStyle>,
    /// How prompts look over a screen set (`dialog`). `None`: the skin's plain prompts.
    pub dialog: Option<DialogStyle>,
    /// The interface sounds by control (`sounds`: `sounds:` names). RQ-UI-09.
    pub sounds: UiSounds,
    /// How hover help looks (`tooltip`). `None`: no hover help.
    pub tooltip: Option<TooltipStyle>,
    /// The mouse pointer (`pointer`). `None`: the system's.
    pub pointer: Option<PointerStyle>,
    pub pack: usize,
}

/// `pointer`: a picture instead of the system's mouse pointer.
#[derive(Debug, Clone, PartialEq)]
pub struct PointerStyle {
    /// The first picture; with `frames`, the ones after it take turns (as a sprite's states).
    pub image: String,
    pub frames: usize,
    /// Frames a second.
    pub rate: f32,
    /// Its size in a window 480 pixels tall (it grows with the window).
    pub size: [f32; 2],
    /// The point that points, from the picture's top-left corner in the units of `size`.
    pub hot: [f32; 2],
}

impl PointerStyle {
    fn parse(g: Get) -> Result<PointerStyle, String> {
        let pair = |key: &str| match g.nums(key).as_deref() {
            None => Ok(None),
            Some([x, y]) => Ok(Some([*x, *y])),
            Some(_) => Err(format!("pointer.{key}: expected [x, y]")),
        };
        let size = pair("size")?.ok_or("pointer: needs a size")?;
        if size.iter().any(|v| !(4.0..=128.0).contains(v)) {
            return Err("pointer.size: expected 4 to 128".into());
        }
        Ok(PointerStyle {
            image: g.str("image").ok_or("pointer: needs an image")?.to_string(),
            frames: g.num("frames").unwrap_or(1.0).clamp(1.0, 64.0) as usize,
            rate: g.num("rate").unwrap_or(10.0).clamp(0.1, 60.0),
            size,
            hot: pair("hot")?.unwrap_or([0.0, 0.0]),
        })
    }

    /// Every picture of it, in order.
    pub fn images(&self) -> Vec<String> {
        (0..self.frames).map(|i| DialogStyle::row(&self.image, i)).collect()
    }
}

/// The interface sounds a skin plays by default, each a name in the rules' `sounds:`
/// (`None`: silent). A widget's own `sound` wins.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UiSounds {
    /// A sprite or plain button (the original: Click).
    pub button: Option<String>,
    /// A text button (the original: sndBeep29b).
    pub text_button: Option<String>,
    /// A message-box capsule (the original: MsgBoxBtn).
    pub capsule: Option<String>,
    /// A message box opening (the original: MsgBoxOpen).
    pub box_open: Option<String>,
    /// A list's scroll arrow (the original: Beep8).
    pub arrow: Option<String>,
}

/// `tooltip`: the original's floating help box (Floaters.cpp 0x4b2ed5): text in `font`,
/// lines 16 px apart, the box the widest line + 20 wide, over a translucent fill with a
/// 1 px frame.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipStyle {
    pub font: Option<String>,
    /// The fill's colour (the original: RGB(0, 0, 100)) and how opaque (its level 75).
    pub fill: [f32; 4],
    /// The frame's colour.
    pub frame: [f32; 4],
    /// The rightmost x the box may reach (the original: 630).
    pub right: i32,
}

impl Default for TooltipStyle {
    fn default() -> Self {
        TooltipStyle { font: None, fill: [0.0, 0.0, 100.0 / 255.0, 0.75], frame: [0.6, 0.6, 0.6, 1.0], right: 630 }
    }
}

/// `text_button`: the original's TextButton (Interceptor.exe paint 0x41932d): a caption
/// centred on the button, two frame lines, a translucent fill while pressed.
#[derive(Debug, Clone, PartialEq)]
pub struct TextButtonStyle {
    /// A sheet font of the skin for the caption (`None`: the TrueType font).
    pub font: Option<String>,
    /// Caption colour (tints the font). The original: RGB(200, 200, 200).
    pub colour: [f32; 4],
    /// The frame lines. The original: RGB(0, 150, 0).
    pub line: [f32; 4],
    /// The pressed fill. The original: RGB(0, 200, 0), translucent.
    pub fill: [f32; 4],
    /// Pictures instead of the lines and the fill (`images: {up, hover, down}`): the ends
    /// keep their shape and the middle is stretched to the button's width.
    pub images: [Option<String>; 3],
    /// How much of the picture each end is, in its pixels (`cap:`); `None`: half its height.
    pub cap: Option<f32>,
}

impl Default for TextButtonStyle {
    fn default() -> Self {
        TextButtonStyle {
            font: None,
            colour: [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 1.0],
            line: [0.0, 150.0 / 255.0, 0.0, 1.0],
            fill: [0.0, 200.0 / 255.0, 0.0, 0.5],
            images: [None, None, None],
            cap: None,
        }
    }
}

/// `dialog`: prompts drawn in a design space with sheet fonts and text buttons (the
/// original's message boxes; their frame art is plan M2 #127).
#[derive(Debug, Clone, PartialEq)]
pub struct DialogStyle {
    /// The design space the dialog is laid out in (scaled to the window, centred).
    pub design: [f32; 2],
    /// The dialog's width, design pixels.
    pub width: i32,
    /// Sheet fonts of the skin for the caption and the text.
    pub title_font: Option<String>,
    pub body_font: Option<String>,
    /// The caption's anchor y below the dialog's top (DrawText, centred on the dialog).
    pub title_y: i32,
    /// Where the text starts below the dialog's top.
    pub body_top: i32,
    /// The spacing of the stacked text buttons.
    pub button_step: i32,
    /// An image tiled over the dialog's body (the original: WrappersDLL 5006).
    pub fill: Option<String>,
    /// The message-box capsule's base sprite (the original: `original:sprite#258`): left
    /// cap, a middle tiled to the width, right cap; pressed the next three rows. `None`:
    /// text buttons.
    pub capsule: Option<String>,
    /// Frame pieces drawn around the dialog (RQ-UI-14).
    pub frame: Vec<FramePiece>,
    /// The original's message box (`kits`): each frame kit's base sprite (8 rows from B:
    /// edges, then corners) by name — `style1`, `style2`, `style3` (the styles' own kits,
    /// with their live pieces after them) and `rows2`, `rows3` (the kits every style uses
    /// when its buttons take two, or three and more, rows). With kits the box is sized and
    /// laid out as the exe does (`app::msgbox`) and `width`, `title_y`, `body_top`,
    /// `button_step` and `frame` are not used.
    pub kits: Vec<(String, String)>,
    /// The style (0-3) of each kind of prompt (`styles`: a notice kind or a prompt name,
    /// and `default`).
    pub styles: Vec<(String, u8)>,
    /// The fill for boxes bigger than `fill` (the original: row 429, 640 × 480).
    pub fill_large: Option<String>,
    /// The boxes of the reports and of important notices, by name (`report_boxes`).
    pub report_boxes: Vec<(String, ReportBox)>,
    /// How the headings and scroll arrows in them look (`heading`, `arrows`).
    pub rows: RowLook,
    /// The boxes that stand beside the star map, by name (`boxes:`, `content::side_box`).
    pub boxes: Vec<(String, super::side_box::BoxStyle)>,
}

/// Where a frame piece sits on its dialog's rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

/// The anchors by name.
pub const ANCHORS: [(&str, Anchor); 8] = [
    ("top_left", Anchor::TopLeft),
    ("top", Anchor::Top),
    ("top_right", Anchor::TopRight),
    ("left", Anchor::Left),
    ("right", Anchor::Right),
    ("bottom_left", Anchor::BottomLeft),
    ("bottom", Anchor::Bottom),
    ("bottom_right", Anchor::BottomRight),
];

/// One piece of a dialog frame: an image at an anchor of the dialog's rectangle, moved
/// by `offset`, optionally repeated along the side it sits on.
#[derive(Debug, Clone, PartialEq)]
pub struct FramePiece {
    pub image: String,
    pub at: Anchor,
    pub offset: [i32; 2],
    /// Repeated across the width (`x`) or height (`y`), inset by `offset` at each end.
    pub tile: Option<char>,
}

impl FramePiece {
    fn parse(g: Get) -> Result<FramePiece, String> {
        let image = g.str("image").ok_or("image: expected an asset")?.to_string();
        let at_name = g.str("at").unwrap_or("top_left");
        let at = ANCHORS.iter().find(|(n, _)| *n == at_name).map(|(_, a)| *a).ok_or(format!(
            "at: '{at_name}' is not one of top_left, top, top_right, left, right, bottom_left, bottom, bottom_right"
        ))?;
        let offset = match g.nums("offset").as_deref() {
            None => [0, 0],
            Some([x, y]) => [*x as i32, *y as i32],
            Some(_) => return Err("offset: expected [x, y]".into()),
        };
        let tile = match g.str("tile") {
            None | Some("none") => None,
            Some("x") => Some('x'),
            Some("y") => Some('y'),
            Some(o) => return Err(format!("tile: '{o}' is not none, x or y")),
        };
        Ok(FramePiece { image, at, offset, tile })
    }
}

impl Default for DialogStyle {
    fn default() -> Self {
        DialogStyle {
            design: [640.0, 480.0],
            width: 320,
            title_font: None,
            body_font: None,
            title_y: 20,
            body_top: 32,
            button_step: 22,
            fill: None,
            capsule: None,
            frame: Vec::new(),
            kits: Vec::new(),
            styles: Vec::new(),
            fill_large: None,
            report_boxes: Vec::new(),
            rows: RowLook::default(),
            boxes: Vec::new(),
        }
    }
}

/// A colour `[r, g, b]` or `[r, g, b, a]`, 0 to 1.
fn colour(n: &crate::formats::yaml::Node) -> Option<[f32; 4]> {
    let v: Vec<f32> = n.as_seq()?.iter().filter_map(|x| x.as_str()?.trim().parse().ok()).collect();
    match v.as_slice() {
        [r, g, b] => Some([*r, *g, *b, 1.0]),
        [r, g, b, a] => Some([*r, *g, *b, *a]),
        _ => None,
    }
}

impl TextButtonStyle {
    /// Parses `text_button: {font, colour, line, fill, images, cap}` over the original's look.
    pub fn parse(g: Get) -> Result<TextButtonStyle, String> {
        let mut s = TextButtonStyle { font: g.str("font").map(str::to_string), ..Default::default() };
        for (k, slot) in [("colour", &mut s.colour), ("line", &mut s.line), ("fill", &mut s.fill)] {
            if let Some(n) = g.node(k) {
                *slot = colour(n).ok_or(format!("{k}: expected [r, g, b] or [r, g, b, a]"))?;
            }
        }
        if let Some(i) = g.node("images") {
            s.images = ["up", "hover", "down"].map(|k| Get(i).str(k).map(str::to_string));
            if s.images[0].is_none() {
                return Err("images: 'up' is missing".into());
            }
        }
        s.cap = g.num("cap").map(|v| v.max(0.0));
        Ok(s)
    }
}

impl DialogStyle {
    /// Where box `name` stands, if the skin places it.
    pub fn box_style(&self, name: &str) -> Option<&super::side_box::BoxStyle> {
        self.boxes.iter().find(|(k, _)| k == name).map(|(_, b)| b)
    }

    /// Every image the style draws (for loading them once): the fill, the capsule's six
    /// sprites and the frame pieces.
    pub fn images(&self) -> Vec<String> {
        let mut v: Vec<String> = self.fill.iter().cloned().collect();
        if let Some(c) = &self.capsule {
            v.extend((0..6).map(|k| if k == 0 { c.clone() } else { format!("{c}+{k}") }));
        }
        v.extend(self.frame.iter().map(|p| p.image.clone()));
        v.extend(self.fill_large.iter().cloned());
        v.extend(self.rows.up.iter().chain(&self.rows.down).cloned());
        for (name, k) in &self.kits {
            // The 8 kit rows and a style kit's live pieces after them.
            let extra = match name.as_str() {
                "style1" => 8,
                "style2" => 3,
                "style3" => 1,
                _ => 0,
            };
            v.extend((0..8 + extra).map(|i| DialogStyle::row(k, i)));
        }
        v
    }

    /// A kit's base sprite by name (`style1`, `rows2` …).
    pub fn kit(&self, name: &str) -> Option<&str> {
        self.kits.iter().find(|(n, _)| n == name).map(|(_, k)| k.as_str())
    }

    /// The style of a kind of prompt: its own, else `default`, else 1 (the exe's common
    /// message box).
    pub fn style_for(&self, kind: &str) -> u8 {
        let find = |k: &str| self.styles.iter().find(|(n, _)| n == k).map(|(_, s)| *s);
        find(kind).or_else(|| find("default")).unwrap_or(1)
    }

    /// The `i`-th picture of a run whose first is `base`: row `i` after a sprite
    /// (`original:sprite#190`, 2 → `…#190+2`), else the last number in the name counted on
    /// (`original:X.dll#1800` → `#1802`, `textures/ball_0.png` → `ball_2.png`).
    pub fn row(base: &str, i: usize) -> String {
        if i == 0 {
            return base.to_string();
        }
        if base.contains("sprite#") {
            return format!("{base}+{i}");
        }
        // The last run of digits: from the end, skip to a digit, then to what is none.
        let digit = |c: char| c.is_ascii_digit();
        let Some(end) = base.rfind(digit).map(|p| p + 1) else { return format!("{base}+{i}") };
        let start =
            base[..end].rfind(|c| !digit(c)).map_or(0, |p| p + base[p..].chars().next().map_or(1, char::len_utf8));
        let Ok(n) = base[start..end].parse::<usize>() else { return format!("{base}+{i}") };
        format!("{}{:0width$}{}", &base[..start], n + i, &base[end..], width = end - start)
    }

    /// Parses `dialog: {design, width, title_font, body_font, title_y, body_top, button_step,
    /// fill, capsule, frame}`.
    pub fn parse(g: Get) -> Result<DialogStyle, String> {
        let d = DialogStyle::default();
        let int = |k: &str, dflt: i32| -> Result<i32, String> {
            match g.num(k) {
                Some(v) if v.fract() == 0.0 && (0.0..10000.0).contains(&v) => Ok(v as i32),
                Some(v) => Err(format!("{k}: {v} is not a whole number of pixels")),
                None => Ok(dflt),
            }
        };
        let design = match g.nums("design").as_deref() {
            Some([w, h]) if *w > 0.0 && *h > 0.0 => [*w, *h],
            Some(_) => return Err("design: expected [width, height]".into()),
            None => d.design,
        };
        Ok(DialogStyle {
            design,
            width: int("width", d.width)?.max(60),
            title_font: g.str("title_font").map(str::to_string),
            body_font: g.str("body_font").map(str::to_string),
            title_y: int("title_y", d.title_y)?,
            body_top: int("body_top", d.body_top)?,
            button_step: int("button_step", d.button_step)?.max(20),
            report_boxes: g
                .map("report_boxes")
                .iter()
                .map(|(k, n)| Ok((k.clone(), ReportBox::parse(Get(n)).map_err(|e| format!("report_boxes.{k}.{e}"))?)))
                .collect::<Result<_, String>>()?,
            rows: RowLook::parse(g)?,
            fill: g.str("fill").map(str::to_string),
            capsule: g.str("capsule").map(str::to_string),
            kits: {
                let mut v = Vec::new();
                for (k, n) in g.map("kits") {
                    if !["style1", "style2", "style3", "rows2", "rows3"].contains(&k.as_str()) {
                        return Err(format!("kits.{k}: not one of style1, style2, style3, rows2, rows3"));
                    }
                    v.push((k.clone(), n.as_str().ok_or(format!("kits.{k}: expected a sprite"))?.to_string()));
                }
                v
            },
            styles: {
                let mut v = Vec::new();
                for (k, n) in g.map("styles") {
                    match n.as_str().and_then(|s| s.parse::<u8>().ok()).filter(|s| *s <= 3) {
                        Some(s) => v.push((k.clone(), s)),
                        None => return Err(format!("styles.{k}: expected a style 0, 1, 2 or 3")),
                    }
                }
                v
            },
            fill_large: g.str("fill_large").map(str::to_string),
            boxes: {
                let mut v = Vec::new();
                for (k, n) in g.map("boxes") {
                    if !super::side_box::BOXES.contains(&k.as_str()) {
                        return Err(format!("boxes.{k}: not one of {}", super::side_box::BOXES.join(", ")));
                    }
                    let b = super::side_box::BoxStyle::parse(Get(n)).map_err(|e| format!("boxes.{k}.{e}"))?;
                    v.push((k.clone(), b));
                }
                v
            },
            frame: match g.node("frame").and_then(|n| n.as_seq()) {
                None => Vec::new(),
                Some(items) => items
                    .iter()
                    .enumerate()
                    .map(|(i, n)| FramePiece::parse(Get(n)).map_err(|e| format!("frame[{i}]: {e}")))
                    .collect::<Result<_, _>>()?,
            },
        })
    }
}

/// A named grid sheet font of a skin (`fonts.<name>`).
#[derive(Debug, Clone, PartialEq)]
pub struct SheetFontDef {
    pub name: String,
    /// The sheet image (an asset reference).
    pub sheet: String,
    /// Glyph top = anchor y − `top`. Default: half the line height (so an anchor is the
    /// line's middle, as with the original's 14 px fonts and their 7).
    pub top: Option<i32>,
    /// Extra drop of wrapped text's first line (the original: 4 for its four small fonts).
    pub wrap_offset: i32,
    /// Extra pixels after every character.
    pub spacing: i32,
    /// How far a line centred on an anchor moves up (the original's small font: 2).
    pub centre_raise: i32,
}

impl SheetFontDef {
    /// Parses `fonts.<name>`: `{sheet, top, wrap_offset, spacing}` or just the sheet.
    pub fn parse(name: &str, g: Get) -> Result<SheetFontDef, String> {
        let sheet = g.0.as_str().or_else(|| g.str("sheet")).ok_or("sheet: expected the font sheet image")?;
        let int = |k: &str| -> Result<Option<i32>, String> {
            match g.num(k) {
                Some(v) if v.fract() == 0.0 && v.abs() < 1000.0 => Ok(Some(v as i32)),
                Some(v) => Err(format!("{k}: {v} is not a whole number of pixels")),
                None => Ok(None),
            }
        };
        Ok(SheetFontDef {
            name: name.to_string(),
            sheet: sheet.to_string(),
            top: int("top")?,
            wrap_offset: int("wrap_offset")?.unwrap_or(0),
            spacing: int("spacing")?.unwrap_or(0),
            centre_raise: int("centre_raise")?.unwrap_or(0),
        })
    }
}

impl Skin {
    /// The look every screen had before skins: dark blue, pale green-grey text.
    pub fn fallback() -> Skin {
        Skin {
            id: "plain".into(),
            colours: [
                [0.02, 0.02, 0.05, 1.0],
                [0.10, 0.12, 0.18, 1.0],
                [0.50, 0.55, 0.60, 1.0],
                [0.85, 0.90, 0.85, 1.0],
                [0.50, 0.55, 0.60, 1.0],
                [1.00, 0.85, 0.40, 1.0],
                [0.20, 0.25, 0.35, 1.0],
            ],
            panel: None,
            focus: None,
            font: None,
            fonts: Vec::new(),
            text_button: None,
            dialog: None,
            sounds: UiSounds::default(),
            tooltip: None,
            pointer: None,
            pack: 0,
        }
    }

    /// A colour by role name (an unknown role gets the text colour).
    pub fn colour(&self, role: &str) -> [f32; 4] {
        ROLES.iter().position(|r| *r == role).map_or(self.colours[3], |i| self.colours[i])
    }

    /// Parses `skins.<id>`; colours not given keep the fallback's.
    pub fn parse(id: &str, g: Get, pack: usize) -> Result<Skin, String> {
        let mut s = Skin { id: id.to_string(), pack, ..Skin::fallback() };
        for (k, v) in g.map("colours") {
            let i = ROLES.iter().position(|r| r == k).ok_or(format!("colours.{k}: not one of {}", ROLES.join(", ")))?;
            let n: Vec<f32> =
                v.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.trim().parse().ok()).collect();
            s.colours[i] = match n.as_slice() {
                [r, g, b] => [*r, *g, *b, 1.0],
                [r, g, b, a] => [*r, *g, *b, *a],
                _ => return Err(format!("colours.{k}: expected [r, g, b] or [r, g, b, a]")),
            };
        }
        let frame = |key: &str| {
            let p = Get(g.node(key)?);
            Some((p.str("image")?.to_string(), p.num("slice").unwrap_or(16.0).max(1.0)))
        };
        (s.panel, s.focus) = (frame("panel"), frame("focus"));
        s.font = g.str("font").map(str::to_string);
        for (name, n) in g.map("fonts") {
            s.fonts.push(SheetFontDef::parse(name, Get(n)).map_err(|e| format!("fonts.{name}: {e}"))?);
        }
        if let Some(n) = g.node("text_button") {
            s.text_button = Some(TextButtonStyle::parse(Get(n)).map_err(|e| format!("text_button: {e}"))?);
        }
        if let Some(n) = g.node("dialog") {
            s.dialog = Some(DialogStyle::parse(Get(n)).map_err(|e| format!("dialog: {e}"))?);
        }
        if let Some(n) = g.node("sounds") {
            let sg = Get(n);
            let name = |k: &str| sg.str(k).filter(|v| *v != "none").map(str::to_string);
            s.sounds = UiSounds {
                button: name("button"),
                text_button: name("text_button"),
                capsule: name("capsule"),
                box_open: name("box_open"),
                arrow: name("arrow"),
            };
        }
        if let Some(n) = g.node("tooltip") {
            let tg = Get(n);
            let mut t = TooltipStyle { font: tg.str("font").map(str::to_string), ..Default::default() };
            for (k, slot) in [("fill", &mut t.fill), ("frame", &mut t.frame)] {
                if let Some(c) = tg.node(k) {
                    *slot = colour(c).ok_or(format!("tooltip.{k}: expected [r, g, b] or [r, g, b, a]"))?;
                }
            }
            if let Some(r) = tg.num("right") {
                t.right = r as i32;
            }
            s.tooltip = Some(t);
        }
        if let Some(n) = g.node("pointer") {
            s.pointer = Some(PointerStyle::parse(Get(n))?);
        }
        // A style naming a font the skin does not define is a mistake worth stopping on.
        let named = |f: &Option<String>| f.as_ref().filter(|f| !s.fonts.iter().any(|d| &d.name == *f)).cloned();
        let missing = [
            s.text_button.as_ref().and_then(|t| named(&t.font)).map(|f| ("text_button.font", f)),
            s.dialog.as_ref().and_then(|d| named(&d.title_font)).map(|f| ("dialog.title_font", f)),
            s.dialog.as_ref().and_then(|d| named(&d.body_font)).map(|f| ("dialog.body_font", f)),
            s.tooltip.as_ref().and_then(|t| named(&t.font)).map(|f| ("tooltip.font", f)),
        ];
        let row_fonts =
            s.dialog.iter().flat_map(|d| d.report_boxes.iter().flat_map(|(_, b)| b.fonts()).chain(&d.rows.font));
        if let Some(f) = row_fonts.into_iter().find(|f| !s.fonts.iter().any(|d| d.name == **f)) {
            return Err(format!("dialog.report_boxes: '{f}' is not one of this skin's fonts"));
        }
        if let Some((k, f)) = missing.into_iter().flatten().next() {
            return Err(format!("{k}: '{f}' is not one of this skin's fonts"));
        }
        Ok(s)
    }
}

/// Reads a sheet font's image (from the player's data or a pack) and its metrics. The
/// image comes back with its grid and key colours made transparent, ready to upload.
pub fn load_sheet(
    content: &super::Content,
    def: &SheetFontDef,
    pack: usize,
) -> Result<(crate::formats::sheetfont::SheetFont, crate::formats::tga::Image), String> {
    use crate::formats::sheetfont::SheetFont;
    // The engine's own caption font is built in memory, not read from a file.
    if def.sheet == super::smallfont::REFERENCE {
        let mut img = super::smallfont::sheet();
        let font = SheetFont::parse(img.width, img.height, &img.rgba)
            .map_err(|e| format!("{}: {e}", def.sheet))?
            .with_advances(super::smallfont::advances());
        font.clear_background(&mut img.rgba);
        return Ok((font, img));
    }
    let mut img = content.load_image(&def.sheet, pack, false)?;
    let font = SheetFont::parse(img.width, img.height, &img.rgba).map_err(|e| format!("{}: {e}", def.sheet))?;
    font.clear_background(&mut img.rgba);
    Ok((font, img))
}

/// The schema of `skins.<id>`.
pub fn schema() -> Ty {
    Ty::Def(vec![
        f(
            "colours",
            Ty::Dict(Box::new(Ty::List(Box::new(Ty::Num)))),
            "background, panel, border, text, dim, accent, highlight",
        ),
        f(
            "panel",
            Ty::Struct(vec![
                f("image", Ty::Asset, "the nine-slice frame image"),
                f("slice", Ty::Num, "corner size, pixels"),
            ]),
            "panel frame",
        ),
        f(
            "focus",
            Ty::Struct(vec![
                f("image", Ty::Asset, "a nine-slice frame image"),
                f("slice", Ty::Num, "corner size, pixels"),
            ]),
            "the frame round the control the keyboard or gamepad is on (default: an outline)",
        ),
        f("font", Ty::Asset, "a TrueType font for the screens"),
        f(
            "fonts",
            Ty::Dict(Box::new(Ty::Either(
                Box::new(Ty::Asset),
                Box::new(Ty::Struct(vec![
                    f("sheet", Ty::Asset, "the grid sheet image (e.g. original:SpritesDLL.dll#23010)"),
                    f("top", Ty::Num, "glyph top = anchor y - top, pixels (default: half the line height)"),
                    f("wrap_offset", Ty::Num, "extra drop of wrapped text's first line, pixels"),
                    f("spacing", Ty::Num, "extra pixels after each character"),
                    f(
                        "centre_raise",
                        Ty::Num,
                        "pixels a line centred on an anchor moves up (the original's small font: 2)",
                    ),
                ])),
            ))),
            "grid sheet bitmap fonts by name, for screen widgets' font:",
        ),
        f(
            "text_button",
            Ty::Struct(vec![
                f("font", Ty::Name, "a sheet font of this skin for the caption"),
                f("colour", Ty::List(Box::new(Ty::Num)), "caption colour, RGB or RGBA (original: 200,200,200)"),
                f("line", Ty::List(Box::new(Ty::Num)), "frame lines (original: 0,150,0)"),
                f("fill", Ty::List(Box::new(Ty::Num)), "pressed fill, RGBA (original: 0,200,0 translucent)"),
                f(
                    "images",
                    Ty::Struct(vec![
                        f("up", Ty::Asset, "the button"),
                        f("hover", Ty::Asset, "under the cursor (default: up)"),
                        f("down", Ty::Asset, "pressed (default: up)"),
                    ]),
                    "pictures instead of the lines and the fill, their middle stretched to the width",
                ),
                f("cap", Ty::Num, "the width of a picture's end, which keeps its shape (default: half its height)"),
            ]),
            "the original's text button: list actions, labelled buttons, dialog buttons",
        ),
        f(
            "sounds",
            Ty::Struct(vec![
                f("button", Ty::Name, "a sprite or plain button (a sounds: name, or none)"),
                f("text_button", Ty::Name, "a text button"),
                f("capsule", Ty::Name, "a message-box capsule"),
                f("box_open", Ty::Name, "a message box opening"),
                f("arrow", Ty::Name, "a list's scroll arrow"),
            ]),
            "the interface sounds by control (names in the rules' sounds:)",
        ),
        f(
            "pointer",
            Ty::Struct(vec![
                f("image", Ty::Asset, "the picture (its first, with frames)"),
                f("frames", Ty::Num, "how many pictures take turns, the next ones after image (default 1)"),
                f("rate", Ty::Num, "frames a second (default 10)"),
                f("size", Ty::Numbers(2), "its size in a window 480 pixels tall; it grows with the window"),
                f("hot", Ty::Numbers(2), "the point that points, in the units of size (default [0, 0])"),
            ]),
            "a picture instead of the system's mouse pointer",
        ),
        f(
            "tooltip",
            Ty::Struct(vec![
                f("font", Ty::Name, "a sheet font of this skin"),
                f("fill", Ty::List(Box::new(Ty::Num)), "the box's fill, RGBA (original: 0,0,100 at 75 %)"),
                f("frame", Ty::List(Box::new(Ty::Num)), "the box's 1 px frame"),
                f("right", Ty::Num, "the rightmost x the box may reach (original: 630)"),
            ]),
            "hover help boxes (widgets' tip)",
        ),
        f(
            "dialog",
            Ty::Struct(vec![
                f("design", Ty::Numbers(2), "the design space the dialog is laid out in"),
                f("width", Ty::Num, "dialog width, design pixels"),
                f("title_font", Ty::Name, "a sheet font of this skin for the caption"),
                f("body_font", Ty::Name, "a sheet font of this skin for the text"),
                f("title_y", Ty::Num, "the caption's anchor y below the top"),
                f("body_top", Ty::Num, "where the text starts below the top"),
                f("button_step", Ty::Num, "spacing of the stacked buttons"),
                f("fill", Ty::Asset, "an image tiled over the dialog's body"),
                f(
                    "capsule",
                    Ty::Asset,
                    "message-box capsule buttons: the base sprite (left, middle, right; pressed +3..+5)",
                ),
                f(
                    "kits",
                    Ty::Struct(vec![
                        f("style1", Ty::Asset, "style 1's kit (original:sprite#163)"),
                        f("style2", Ty::Asset, "style 2's kit (original:sprite#179)"),
                        f("style3", Ty::Asset, "style 3's kit (original:sprite#190)"),
                        f("rows2", Ty::Asset, "the kit for two button rows (original:sprite#242)"),
                        f("rows3", Ty::Asset, "the kit for three or four rows (original:sprite#250)"),
                    ]),
                    "the original's message box: frame kits by name",
                ),
                f(
                    "styles",
                    Ty::Dict(Box::new(Ty::Num)),
                    "the style (0-3) per prompt kind (a notice kind, a prompt name, or default)",
                ),
                f(
                    "report_boxes",
                    Ty::Dict(Box::new(ReportBox::schema())),
                    "the boxes of the reports (weekly, monthly, module_built, research_complete, cargo_delivered) and of notice kinds",
                ),
                f(
                    "heading",
                    Ty::Struct(vec![
                        f("font", Ty::Name, "a sheet font of this skin"),
                        f("colour", Ty::List(Box::new(Ty::Num)), "a tint for it"),
                    ]),
                    "headings and sums in the boxes' rows",
                ),
                f(
                    "arrows",
                    Ty::Struct(vec![
                        f("up", Ty::List(Box::new(Ty::Asset)), "images: normal, under the pointer, pressed"),
                        f("down", Ty::List(Box::new(Ty::Asset)), "the same, down"),
                        f("size", Ty::Num, "how big they are drawn, design pixels (the images' own size)"),
                    ]),
                    "the boxes' scroll arrows",
                ),
                f("fill_large", Ty::Asset, "the fill for boxes bigger than fill (original: sprite#429)"),
                f(
                    "boxes",
                    Ty::Struct(super::side_box::BoxStyle::schema()),
                    "boxes placed beside the star map, by name",
                ),
                f(
                    "frame",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("image", Ty::Asset, "the piece's image"),
                        f(
                            "at",
                            Ty::Enum(&[
                                "top_left",
                                "top",
                                "top_right",
                                "left",
                                "right",
                                "bottom_left",
                                "bottom",
                                "bottom_right",
                            ]),
                            "where on the dialog",
                        ),
                        f("offset", Ty::Numbers(2), "moved by [x, y]"),
                        f("tile", Ty::Enum(&["none", "x", "y"]), "repeated along the side (inset by offset)"),
                    ]))),
                    "frame pieces around the dialog",
                ),
            ]),
            "prompts in sheet fonts with stacked text buttons",
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn a_run_of_pictures_counts_on_from_its_first() {
        let row = |b: &str| DialogStyle::row(b, 2);
        assert_eq!(row("original:sprite#190"), "original:sprite#190+2");
        assert_eq!(row("original:SpritesDLL.dll#1799"), "original:SpritesDLL.dll#1801");
        assert_eq!(row("textures/ball_0.png"), "textures/ball_2.png");
        assert_eq!(row("a/f009.png"), "a/f011.png", "leading zeros stay");
        assert_eq!(DialogStyle::row("a/x_7.png", 0), "a/x_7.png");
    }

    #[test]
    fn skins_parse_colours_with_fallbacks() {
        let n = yaml::parse("colours: {text: [1, 0.5, 0], panel: [0, 0, 0, 0.5]}\npanel: {image: p.png, slice: 20}")
            .unwrap();
        let s = Skin::parse("deco", Get(&n), 1).unwrap();
        assert_eq!(s.colour("text"), [1.0, 0.5, 0.0, 1.0]);
        assert_eq!(s.colour("panel"), [0.0, 0.0, 0.0, 0.5]);
        assert_eq!(s.colour("accent"), Skin::fallback().colour("accent"), "unset roles keep the fallback");
        assert_eq!(s.panel, Some(("p.png".into(), 20.0)));
        let bad = yaml::parse("colours: {glow: [1, 1, 1]}").unwrap();
        assert!(Skin::parse("x", Get(&bad), 0).unwrap_err().contains("glow"));
    }

    #[test]
    fn sheet_fonts_parse_with_their_anchor_rules() {
        let n = yaml::parse("fonts:\n  body: {sheet: a.png, top: 7, wrap_offset: 4}\n  big: b.png").unwrap();
        let s = Skin::parse("x", Get(&n), 0).unwrap();
        assert_eq!(
            s.fonts[0],
            SheetFontDef {
                name: "body".into(),
                sheet: "a.png".into(),
                top: Some(7),
                wrap_offset: 4,
                spacing: 0,
                centre_raise: 0
            }
        );
        assert_eq!((s.fonts[1].sheet.as_str(), s.fonts[1].top), ("b.png", None));
        let bad = yaml::parse("fonts: {x: {sheet: a.png, top: 2.5}}").unwrap();
        assert!(Skin::parse("x", Get(&bad), 0).unwrap_err().contains("fonts.x: top"));
        let none = yaml::parse("fonts: {x: {top: 2}}").unwrap();
        assert!(Skin::parse("x", Get(&none), 0).is_err());
    }

    #[test]
    fn text_button_and_dialog_styles_parse_over_the_originals_look() {
        let n = yaml::parse(
            "fonts: {small: builtin:small, body: b.png}\ntext_button: {font: small, line: [0, 1, 0]}\n\
             dialog: {width: 280, title_font: body, body_font: body, title_y: 54}",
        )
        .unwrap();
        let s = Skin::parse("x", Get(&n), 0).unwrap();
        let t = s.text_button.unwrap();
        assert_eq!(
            (t.font.as_deref(), t.line, t.colour),
            (Some("small"), [0.0, 1.0, 0.0, 1.0], TextButtonStyle::default().colour)
        );
        let d = s.dialog.unwrap();
        assert_eq!((d.width, d.title_y, d.body_top, d.design), (280, 54, 32, [640.0, 480.0]));
        let t = yaml::parse("text_button: {images: {up: a.png, down: b.png}, cap: 9}").unwrap();
        let t = Skin::parse("x", Get(&t), 0).unwrap().text_button.unwrap();
        assert_eq!((t.images[0].as_deref(), &t.images[1], t.cap), (Some("a.png"), &None, Some(9.0)));
        let bad = yaml::parse("text_button: {images: {down: b.png}}").unwrap();
        assert!(Skin::parse("x", Get(&bad), 0).unwrap_err().contains("'up' is missing"));
        let bad = yaml::parse("text_button: {font: nope}").unwrap();
        assert!(Skin::parse("x", Get(&bad), 0).unwrap_err().contains("text_button.font: 'nope'"));
        let fr = yaml::parse(
            "dialog: {fill: f.png, capsule: 'original:sprite#258', frame: [{image: t.png, at: top, offset: [0, -10], tile: x}, {image: c.png}]}",
        )
        .unwrap();
        let fd = Skin::parse("x", Get(&fr), 0).unwrap().dialog.unwrap();
        assert_eq!(
            fd.frame[0],
            FramePiece { image: "t.png".into(), at: Anchor::Top, offset: [0, -10], tile: Some('x') }
        );
        assert_eq!(fd.frame[1].at, Anchor::TopLeft);
        assert_eq!(fd.images().len(), 1 + 6 + 2);
        assert_eq!(fd.images()[2], "original:sprite#258+1");
        let kd = yaml::parse(
            "dialog: {kits: {style3: 'original:sprite#190', rows2: 'original:sprite#242'}, styles: {default: 1, report: 2}, fill_large: big.png}",
        )
        .unwrap();
        let kk = Skin::parse("x", Get(&kd), 0).unwrap().dialog.unwrap();
        assert_eq!(kk.images().len(), 1 + 9 + 8, "fill_large, kit 190 with its ornament, kit 242");
        assert_eq!(kk.images()[9], "original:sprite#190+8");
        assert_eq!(
            (kk.kit("rows2"), kk.style_for("report"), kk.style_for("damage")),
            (Some("original:sprite#242"), 2, 1)
        );
        assert_eq!(DialogStyle::default().style_for("x"), 1, "the exe's common box: style 1");
        let bk = yaml::parse("dialog: {styles: {report: 5}}").unwrap();
        assert!(Skin::parse("x", Get(&bk), 0).unwrap_err().contains("styles.report"));
        let bk2 = yaml::parse("dialog: {kits: {style9: a.png}}").unwrap();
        assert!(Skin::parse("x", Get(&bk2), 0).unwrap_err().contains("kits.style9"));
        let badf = yaml::parse("dialog: {frame: [{image: a.png, at: middle}]}").unwrap();
        assert!(Skin::parse("x", Get(&badf), 0).unwrap_err().contains("frame[0]: at"));
        let snd = yaml::parse(
            "fonts: {body: b.png}\nsounds: {button: ui_click, arrow: none}\ntooltip: {font: body, right: 600}",
        )
        .unwrap();
        let ss = Skin::parse("x", Get(&snd), 0).unwrap();
        assert_eq!((ss.sounds.button.as_deref(), ss.sounds.arrow.as_deref()), (Some("ui_click"), None));
        let tt = ss.tooltip.unwrap();
        assert_eq!((tt.font.as_deref(), tt.right, tt.fill), (Some("body"), 600, TooltipStyle::default().fill));
        let bad = yaml::parse("dialog: {width: 1.5}").unwrap();
        assert!(Skin::parse("x", Get(&bad), 0).unwrap_err().contains("dialog: width"));
    }

    #[test]
    fn the_default_campaigns_generated_fonts_are_grid_sheets() {
        use crate::formats::sheetfont::SheetFont;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/default/textures");
        for (file, pitch, line_height) in [("font_body.png", 13, 10), ("font_title.png", 23, 20)] {
            let bytes = std::fs::read(dir.join(file)).unwrap();
            let img = super::super::decode_image_file(file, &bytes, None).unwrap();
            let f = SheetFont::parse(img.width, img.height, &img.rgba).unwrap();
            assert_eq!((f.pitch, f.line_height), (pitch, line_height), "{file}");
            assert!(f.advance('A') > 0 && f.advance(' ') == f.advance('e'), "{file}");
            assert!(f.glyph(f.glyph_of('j').unwrap()).unwrap().width > 0, "{file}: descender glyphs are drawn");
        }
    }
}
