//! # TGA (Truevision Targa) images
//!
//! The original cockpits, HUD pieces and menu screens are uncompressed 16-bit TGA images
//! (stored as `TARG` resources). Mods can also ship TGA textures. This reader supports
//! the common variants: 16-bit (RGB555), 24-bit and 32-bit true colour, 8-bit
//! colour-mapped (palettised — used by the original sprites), and the run-length-encoded
//! (RLE) versions of each.
//!
//! A TGA file is an 18-byte header, an optional id string, then pixels. Bit 5 of the
//! *descriptor* byte says whether rows run top-to-bottom; otherwise they are stored
//! bottom-up and we flip them so row 0 of our output is always the top.
//!
//! The original cockpits mark see-through areas with one exact colour (a *colour key*):
//! pure cyan, RGB555 `0x03DF`. [`decode`] can turn that colour transparent.

use super::{FResult, FormatError, Reader};

/// A decoded image: 8-bit RGBA, rows top to bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The colour key used by the original cockpit art (RGB555 cyan).
pub const COCKPIT_KEY_555: u16 = 0x03df;

/// Makes every pixel of the top-left pixel's colour transparent. The original's
/// interface sprites each carry their own key colour in their corners — red `0x7C00`,
/// magenta `0x7C1F`, cyan `0x03DF` or `0x03FF` (read from the sprites' pixels; that the
/// corner is the key is derived) — so a sprite is keyed by its own corner.
pub fn key_corner(img: &mut Image) {
    if img.rgba.len() < 4 {
        return;
    }
    let key = [img.rgba[0], img.rgba[1], img.rgba[2], img.rgba[3]];
    for p in img.rgba.chunks_exact_mut(4) {
        if p == key {
            p[3] = 0;
        }
    }
}

/// Clears the black plate round a scroll arrow: every pure black pixel that hangs together with
/// the image's transparent rim. The original paints its arrows on such a plate and lays them
/// over black columns; anywhere else it shows as a black square. Black lines inside the
/// arrow do not touch the plate, so they stay.
pub fn clear_plate(img: &mut Image) {
    let (w, h) = (img.width as usize, img.height as usize);
    // A flood fill: start at the transparent pixels, and let each cleared one look at its
    // neighbours in turn. (`todo` is a stack; a recursive function could run out of its own.)
    let mut todo: Vec<usize> = (0..w * h).filter(|i| img.rgba[i * 4 + 3] == 0).collect();
    while let Some(i) = todo.pop() {
        let (x, y) = (i % w, i / w);
        let beside =
            [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for k in beside.into_iter().flatten() {
            if img.rgba[k * 4..k * 4 + 4] == [0, 0, 0, 255] {
                img.rgba[k * 4 + 3] = 0;
                todo.push(k);
            }
        }
    }
}

/// Fades out the edge of a keyed sprite over `px` pixels: a pixel next to a transparent one
/// becomes nearly transparent, one `px` steps in is untouched. For art whose edge was painted
/// to match a plate it is not drawn on.
pub fn feather(img: &mut Image, px: u8) {
    let (w, h) = (img.width as i32, img.height as i32);
    let clear =
        |rgba: &[u8], x: i32, y: i32| x < 0 || y < 0 || x >= w || y >= h || rgba[(y * w + x) as usize * 4 + 3] == 0;
    let reach = px as i32;
    let alphas: Vec<u8> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let own = img.rgba[i as usize * 4 + 3];
            let mut nearest = f32::MAX;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    if clear(&img.rgba, x + dx, y + dy) {
                        nearest = nearest.min(((dx * dx + dy * dy) as f32).sqrt());
                    }
                }
            }
            (own as f32 * (nearest / (px as f32 + 1.0)).min(1.0)) as u8
        })
        .collect();
    for (p, a) in img.rgba.chunks_exact_mut(4).zip(alphas) {
        p[3] = a;
    }
}

/// Decodes a TGA. If `key555` is `Some`, 16-bit pixels with exactly that value become
/// fully transparent.
pub fn decode(data: &[u8], key555: Option<u16>) -> FResult<Image> {
    let r = Reader::new(data);
    let id_len = r.bytes(0, 1)?[0] as usize;
    let colour_map_type = r.bytes(1, 1)?[0];
    let image_type = r.bytes(2, 1)?[0];
    let width = r.u16(12)? as u32;
    let height = r.u16(14)? as u32;
    let bpp = r.bytes(16, 1)?[0];
    let descriptor = r.bytes(17, 1)?[0];
    // Image types: 2 true colour, 10 true colour RLE, 1 colour-mapped, 9 colour-mapped RLE.
    let (rle, mapped) = match image_type {
        2 => (false, false),
        10 => (true, false),
        1 => (false, true),
        9 => (true, true),
        t => return Err(FormatError::Unsupported(format!("TGA image type {t}"))),
    };
    if mapped != (colour_map_type == 1) {
        return Err(FormatError::Invalid("TGA colour map does not match the image type".into()));
    }
    let bytes_pp = match (mapped, bpp) {
        (true, 8) => 1,
        (false, 16 | 15) => 2,
        (false, 24) => 3,
        (false, 32) => 4,
        (_, b) => return Err(FormatError::Unsupported(format!("TGA {b} bits per pixel"))),
    };
    // The colour map (palette), if any, sits between the id string and the pixels.
    let mut src = 18 + id_len;
    let palette: Vec<[u8; 4]> = if colour_map_type == 1 {
        let first = r.u16(3)? as usize;
        let len = r.u16(5)? as usize;
        let entry_bytes = (r.bytes(7, 1)?[0] as usize).div_ceil(8);
        let mut pal = vec![[0, 0, 0, 255]; first + len];
        for (i, entry) in pal.iter_mut().skip(first).enumerate() {
            let e = r.bytes(src + i * entry_bytes, entry_bytes)?;
            *entry = match entry_bytes {
                2 => {
                    let [r, g, b] = super::xtxr::rgb555(u16::from_le_bytes([e[0], e[1]]));
                    [r, g, b, 255]
                }
                3 => [e[2], e[1], e[0], 255],
                4 => [e[2], e[1], e[0], e[3]],
                n => return Err(FormatError::Unsupported(format!("TGA {n}-byte palette entries"))),
            };
        }
        src += len * entry_bytes;
        pal
    } else {
        Vec::new()
    };
    let pixel_count = (width as usize) * (height as usize);
    // Step 1: gather the raw pixels (expanding RLE packets if needed).
    let raw: Vec<u8> = if rle {
        // One byte of input makes at most 128 of output: a small file cannot claim a huge one.
        let mut out = Vec::with_capacity((pixel_count * bytes_pp).min(r.len() * 128));
        while out.len() < pixel_count * bytes_pp {
            let header = r.bytes(src, 1)?[0];
            src += 1;
            let run = (header & 0x7f) as usize + 1;
            if header & 0x80 != 0 {
                // Repeat packet: one pixel repeated `run` times.
                let px = r.bytes(src, bytes_pp)?;
                src += bytes_pp;
                for _ in 0..run {
                    out.extend_from_slice(px);
                }
            } else {
                // Raw packet: `run` literal pixels.
                out.extend_from_slice(r.bytes(src, run * bytes_pp)?);
                src += run * bytes_pp;
            }
        }
        out.truncate(pixel_count * bytes_pp);
        out
    } else {
        r.bytes(src, pixel_count * bytes_pp)?.to_vec()
    };
    // Step 2: convert each pixel to RGBA, flipping rows if stored bottom-up.
    let top_down = descriptor & 0x20 != 0;
    let mut rgba = vec![0u8; pixel_count * 4];
    let w = width as usize;
    for y in 0..height as usize {
        let src_row = if top_down { y } else { height as usize - 1 - y };
        for x in 0..w {
            let s = (src_row * w + x) * bytes_pp;
            let d = (y * w + x) * 4;
            let px = &raw[s..s + bytes_pp];
            let colour = match bytes_pp {
                1 => *palette.get(px[0] as usize).ok_or(FormatError::Invalid(format!("palette index {}", px[0])))?,
                2 => {
                    let v = u16::from_le_bytes([px[0], px[1]]);
                    let [r, g, b] = super::xtxr::rgb555(v);
                    // Keyed pixels become transparent *black*: if they kept their cyan,
                    // texture filtering would blend cyan into the edges of the art.
                    if key555 == Some(v & 0x7fff) {
                        [0, 0, 0, 0]
                    } else {
                        [r, g, b, 255]
                    }
                }
                // TGA stores true colour as B, G, R(, A).
                3 => [px[2], px[1], px[0], 255],
                _ => [px[2], px[1], px[0], px[3]],
            };
            rgba[d..d + 4].copy_from_slice(&colour);
        }
    }
    Ok(Image { width, height, rgba })
}

#[cfg(test)]
pub(crate) fn build_test_tga(w: u16, h: u16, bpp: u8, top_down: bool, pixels: &[u8]) -> Vec<u8> {
    let mut d = vec![0u8; 18];
    d[2] = 2;
    d[12..14].copy_from_slice(&w.to_le_bytes());
    d[14..16].copy_from_slice(&h.to_le_bytes());
    d[16] = bpp;
    d[17] = if top_down { 0x20 } else { 0 };
    d.extend_from_slice(pixels);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_file_cannot_claim_a_huge_picture() {
        let mut f = build_test_tga(1, 1, 32, true, &[1, 2, 3, 4]);
        f[2] = 10; // run-length coded
        f[12..16].copy_from_slice(&[0xff; 4]); // 65,535 x 65,535
        assert!(decode(&f, None).is_err());
    }

    #[test]
    fn decodes_16_bit_with_colour_key_and_flips_rows() {
        // 1x2 image stored bottom-up: bottom pixel red, top pixel the cyan key.
        let mut px = Vec::new();
        px.extend_from_slice(&0x7c00u16.to_le_bytes());
        px.extend_from_slice(&COCKPIT_KEY_555.to_le_bytes());
        let img = decode(&build_test_tga(1, 2, 16, false, &px), Some(COCKPIT_KEY_555)).unwrap();
        assert_eq!(&img.rgba[0..4], &[0, 0, 0, 0], "top row is the key colour: transparent black");
        assert_eq!(&img.rgba[4..8], &[255, 0, 0, 255]);
    }

    #[test]
    fn decodes_24_and_32_bit_bgr() {
        let img = decode(&build_test_tga(1, 1, 24, true, &[1, 2, 3]), None).unwrap();
        assert_eq!(img.rgba, vec![3, 2, 1, 255]);
        let img = decode(&build_test_tga(1, 1, 32, true, &[1, 2, 3, 4]), None).unwrap();
        assert_eq!(img.rgba, vec![3, 2, 1, 4]);
    }

    #[test]
    fn decodes_rle() {
        let mut d = build_test_tga(3, 1, 24, true, &[]);
        d[2] = 10;
        d.extend_from_slice(&[0x81, 9, 8, 7]); // repeat 2x
        d.extend_from_slice(&[0x00, 1, 2, 3]); // 1 raw
        let img = decode(&d, None).unwrap();
        assert_eq!(img.rgba, vec![7, 8, 9, 255, 7, 8, 9, 255, 3, 2, 1, 255]);
    }

    /// A colour-mapped TGA: `palette` entries are 24-bit BGR.
    fn mapped(w: u16, h: u16, palette: &[[u8; 3]], rle: bool, pixels: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; 18];
        d[1] = 1;
        d[2] = if rle { 9 } else { 1 };
        d[5..7].copy_from_slice(&(palette.len() as u16).to_le_bytes());
        d[7] = 24;
        d[12..14].copy_from_slice(&w.to_le_bytes());
        d[14..16].copy_from_slice(&h.to_le_bytes());
        d[16] = 8;
        d[17] = 0x20;
        for p in palette {
            d.extend_from_slice(p);
        }
        d.extend_from_slice(pixels);
        d
    }

    #[test]
    fn decodes_colour_mapped_images() {
        let pal = [[0, 0, 255], [255, 0, 0]]; // BGR: red, blue
        let img = decode(&mapped(2, 1, &pal, false, &[1, 0]), None).unwrap();
        assert_eq!(img.rgba, vec![0, 0, 255, 255, 255, 0, 0, 255]);
        let img = decode(&mapped(3, 1, &pal, true, &[0x82, 1]), None).unwrap();
        assert_eq!(img.rgba, [0, 0, 255, 255].repeat(3));
        assert!(matches!(decode(&mapped(1, 1, &pal, false, &[7]), None), Err(FormatError::Invalid(_))));
    }

    #[test]
    fn rejects_unsupported_and_truncated() {
        let mut d = build_test_tga(1, 1, 8, true, &[0]);
        assert!(matches!(decode(&d, None), Err(FormatError::Unsupported(_))));
        d[16] = 24;
        d[2] = 3;
        assert!(matches!(decode(&d, None), Err(FormatError::Unsupported(_))));
        d[2] = 2;
        d[1] = 1;
        assert!(matches!(decode(&d, None), Err(FormatError::Invalid(_))), "map present but true-colour type");
        assert!(decode(&build_test_tga(4, 4, 24, true, &[0; 5]), None).is_err());
    }

    #[test]
    fn a_feathered_edge_fades_towards_what_is_transparent() {
        // A row 9 high, its left column clear: the alpha rises with the distance from it. (Rows
        // near the top and bottom fade towards the outside too: look at the middle one.)
        let (w, h) = (12, 9);
        let mut img = Image { width: w, height: h, rgba: vec![200; (w * h * 4) as usize] };
        for (i, p) in img.rgba.chunks_exact_mut(4).enumerate() {
            p[3] = if i as u32 % w == 0 { 0 } else { 255 };
        }
        feather(&mut img, 3);
        let a = |x: u32| img.rgba[((4 * w + x) * 4 + 3) as usize];
        assert!(a(0) == 0 && a(1) < a(2) && a(2) < a(3) && a(3) < 255, "{} {} {}", a(1), a(2), a(3));
        assert_eq!(a(5), 255);
    }

    #[test]
    fn an_arrows_black_plate_goes_and_its_own_black_stays() {
        // A key-coloured rim, a black plate, and a ring of green round one black pixel.
        let map = ["kkkkkkk", "k#####k", "k#ggg#k", "k#g#g#k", "k#ggg#k", "k#####k", "kkkkkkk"];
        let map = map.concat();
        let rgba = map.chars().flat_map(|c| match c {
            'k' => [0, 255, 255, 255],
            'g' => [57, 82, 41, 255],
            _ => [0, 0, 0, 255],
        });
        let mut img = Image { width: 7, height: 7, rgba: rgba.collect() };
        clear_plate(&mut img);
        assert!(img.rgba.chunks(4).all(|p| p[3] == 255), "nothing transparent to start from");
        key_corner(&mut img);
        clear_plate(&mut img);
        let seen = img.rgba.chunks(4).filter(|p| p[3] == 255).count();
        assert_eq!((seen, img.rgba[(3 * 7 + 3) * 4 + 3], img.rgba[(7 + 1) * 4 + 3]), (9, 255, 0));
    }

    #[test]
    fn a_sprite_is_keyed_by_its_corner_colour() {
        let mut img = Image { width: 2, height: 1, rgba: vec![255, 0, 0, 255, 9, 9, 9, 255] };
        key_corner(&mut img);
        assert_eq!((img.rgba[3], img.rgba[7]), (0, 255));
    }
}
