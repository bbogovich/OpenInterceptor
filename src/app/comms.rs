//! # Who is talking on the radio (Stage 6.6)
//!
//! For each received message, and while a voice clip plays, the MFD shows who is talking: the
//! voice set's `face` (a still picture, or a Smacker clip that loops) under static, and its
//! `name`. A voice without a face gets an animated signal graphic, so a campaign with no
//! portrait art still shows that someone is on the air. When and how long is decided by
//! [`crate::hud::received::Inbox`]; this module owns the pictures.
//!
//! Faces are loaded the first time they show, not with the battle: most voice sets never
//! speak in a given battle, and a talking-head clip is a few megabytes once decoded. A face
//! that fails to load is reported once and drawn as the signal graphic.

use crate::content::rules::{Ruleset, VoiceSet};
use crate::content::Content;
use crate::formats::smacker::Smacker;
use crate::hud::draw::Talk;
use crate::hud::received::Picture;
use macroquad::prelude::*;

/// A loaded face.
enum Face {
    /// Every frame of a clip, and the seconds each is shown.
    Clip(Vec<Texture2D>, f32),
    Still(Texture2D),
    /// Tried and failed (or none given): the signal graphic.
    Signal,
}

/// The pictures of those who can speak.
pub struct Comms {
    /// Per voice set, its face, its name as shown and its colour; `None` until it first speaks.
    faces: Vec<Option<(Face, String, Option<Color>)>>,
    noise: Texture2D,
}

/// The size of the noise picture; half of it, taken at a random place, covers a face.
const NOISE: (u16, u16) = (160, 120);

/// Grey noise as RGBA bytes, the same every time.
fn noise_pixels(count: usize) -> Vec<u8> {
    let mut seed = 0x9e37_79b9_u32;
    let mut out = Vec::with_capacity(count * 4);
    for _ in 0..count {
        // xorshift32: a few bit operations make a well mixed next number.
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let v = (seed >> 24) as u8;
        out.extend([v, v, v, 255]);
    }
    out
}

impl Comms {
    /// The noise picture, which bad reception on the instruments shares.
    pub fn noise(&self) -> &Texture2D {
        &self.noise
    }
}

impl Default for Comms {
    fn default() -> Self {
        let noise = Texture2D::from_rgba8(NOISE.0, NOISE.1, &noise_pixels(NOISE.0 as usize * NOISE.1 as usize));
        noise.set_filter(FilterMode::Nearest); // square grains, not a blur
        Comms { faces: Vec::new(), noise }
    }
}

impl Comms {
    /// Makes the face of `speaker` (a voice set) ready to be shown.
    pub fn load(&mut self, content: &Content, rules: &Ruleset, speaker: Option<usize>) {
        let Some((v, voice)) = speaker.and_then(|v| Some((v, rules.voices.get(v)?))) else { return };
        if self.faces.len() < rules.voices.len() {
            self.faces.resize_with(rules.voices.len(), || None);
        }
        if self.faces[v].is_none() {
            let name = voice.name.as_deref().unwrap_or(&voice.id).to_uppercase();
            let color = voice.color.map(|[r, g, b]| Color::new(r, g, b, 1.0));
            self.faces[v] = Some((load_face(content, voice), name, color));
        }
    }

    /// What the MFD shows of `picture` at battle time `now`.
    pub fn talk(&self, picture: Picture, now: f64) -> Talk<'_> {
        let since = (now - picture.from).max(0.0) as f32;
        let known = picture.speaker.and_then(|v| self.faces.get(v)).and_then(Option::as_ref);
        let face = match known.map(|(f, ..)| f) {
            Some(Face::Clip(frames, ft)) if !frames.is_empty() => {
                Some(&frames[(since / ft.max(0.01)) as usize % frames.len()])
            }
            Some(Face::Still(t)) => Some(t),
            _ => None,
        };
        let name = known.map_or("INCOMING MESSAGE", |(_, n, _)| n);
        let color = known.and_then(|(.., c)| *c);
        Talk { face, noise: &self.noise, name, color, since, left: (picture.until - now) as f32 }
    }
}

/// Loads a voice set's face: a Smacker clip (`.smk`, possibly inside an MPSRC pack),
/// a picture, or the signal graphic.
fn load_face(content: &Content, voice: &VoiceSet) -> Face {
    let Some(reference) = &voice.face else { return Face::Signal };
    let made = if reference.to_ascii_lowercase().ends_with(".smk") {
        content.read_asset(reference, voice.pack).and_then(|bytes| clip_frames(&bytes))
    } else {
        content.load_image(reference, voice.pack, false).map(|img| {
            let t = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
            t.set_filter(FilterMode::Linear);
            Face::Still(t)
        })
    };
    made.unwrap_or_else(|e| {
        eprintln!("voices.{}: face {reference}: {e}", voice.id);
        Face::Signal
    })
}

/// Every frame of a Smacker clip as a texture.
fn clip_frames(bytes: &[u8]) -> Result<Face, String> {
    let mut s = Smacker::new(bytes).map_err(|e| e.to_string())?;
    let (w, h) = (s.width as u16, s.out_height() as u16);
    let mut frames = Vec::with_capacity(s.frames as usize);
    while s.next_frame().map_err(|e| e.to_string())?.is_some() {
        let t = Texture2D::from_rgba8(w, h, &s.rgba());
        t.set_filter(FilterMode::Linear);
        frames.push(t);
    }
    Ok(Face::Clip(frames, s.frame_time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_is_grey_and_uneven() {
        let p = noise_pixels(400);
        assert_eq!(p.len(), 1600);
        assert!(p.chunks(4).all(|c| c[0] == c[1] && c[1] == c[2] && c[3] == 255));
        let bright = p.chunks(4).filter(|c| c[0] > 127).count();
        assert!((140..260).contains(&bright), "about half of it is bright: {bright}");
    }
}
