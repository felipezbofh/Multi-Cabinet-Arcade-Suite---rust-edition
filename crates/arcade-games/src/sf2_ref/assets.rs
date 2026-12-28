#![allow(dead_code, unused_imports, clippy::all)]
//! Runtime RLE background decoder, crisp arcade 8x8 bitmap font, and Simpsons character/enemy/item
//! sprite renderers. Zero external files or ROMs are accessed at build or runtime.

use crate::sf2_ref::assets_bg::{PackedScreen, BG_DATA, BG_SCREENS, NUM_BG_SCREENS};
use crate::sf2_ref::assets_spr::{PackedSprite, NUM_SPRITES, SPRITES, SPR_DATA};

#[derive(Clone, Debug)]
pub struct DecodedRgba {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Decodes a `PackedScreen` (256-color RGB palette + RLE stream) into RGBA bytes.
pub fn decode_packed_screen(screen: &PackedScreen) -> DecodedRgba {
    let w = screen.width as usize;
    let h = screen.height as usize;
    let pal = &BG_DATA[screen.pal_offset..screen.pal_offset + 256 * 3];
    let rle = &BG_DATA[screen.rle_offset..screen.rle_offset + screen.rle_len];
    let mut rgba = vec![0u8; w * h * 4];
    let mut out_px = 0usize;
    let total_px = w * h;
    let mut i = 0usize;
    while i + 1 < rle.len() && out_px < total_px {
        let count = rle[i] as usize;
        let idx = rle[i + 1] as usize;
        i += 2;
        let r = pal[idx * 3];
        let g = pal[idx * 3 + 1];
        let b = pal[idx * 3 + 2];
        let end = (out_px + count).min(total_px);
        while out_px < end {
            let di = out_px * 4;
            rgba[di] = r;
            rgba[di + 1] = g;
            rgba[di + 2] = b;
            rgba[di + 3] = 255;
            out_px += 1;
        }
    }
    DecodedRgba {
        width: w,
        height: h,
        rgba,
    }
}

/// Decodes a `PackedSprite` (64-color palette, index 0 = transparent, RLE stream) into RGBA bytes.
pub fn decode_packed_sprite(spr: &PackedSprite) -> DecodedRgba {
    let w = spr.width as usize;
    let h = spr.height as usize;
    let nc = spr.num_colors as usize;
    let pal = &SPR_DATA[spr.pal_offset..spr.pal_offset + nc * 3];
    let rle = &SPR_DATA[spr.rle_offset..spr.rle_offset + spr.rle_len];
    let mut rgba = vec![0u8; w * h * 4];
    let mut out_px = 0usize;
    let total_px = w * h;
    let mut i = 0usize;
    while i + 1 < rle.len() && out_px < total_px {
        let count = rle[i] as usize;
        let idx = rle[i + 1] as usize;
        i += 2;
        let end = (out_px + count).min(total_px);
        if idx == 0 || idx >= nc {
            out_px = end;
        } else {
            let r = pal[idx * 3];
            let g = pal[idx * 3 + 1];
            let b = pal[idx * 3 + 2];
            while out_px < end {
                let di = out_px * 4;
                rgba[di] = r;
                rgba[di + 1] = g;
                rgba[di + 2] = b;
                rgba[di + 3] = 255;
                out_px += 1;
            }
        }
    }
    DecodedRgba {
        width: w,
        height: h,
        rgba,
    }
}

/// Blits a decoded RGBA sprite anchored at bottom-center `(cx, bottom_y)` with optional horizontal flip & tint.
#[allow(clippy::too_many_arguments)]
pub fn blit_sprite_rgba(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    spr: &DecodedRgba,
    cx: i32,
    bottom_y: i32,
    flip_x: bool,
    flash_white: bool,
    tint_rgb: (i16, i16, i16),
) {
    let sw = spr.width as i32;
    let sh = spr.height as i32;
    let x0 = cx - sw / 2;
    let y0 = bottom_y - sh;
    for sy in 0..sh {
        let dy = y0 + sy;
        if dy < 0 || dy >= fb_h as i32 {
            continue;
        }
        let dst_row = dy as usize * fb_w;
        let src_row = sy as usize * spr.width;
        for sx in 0..sw {
            let dx = x0 + if flip_x { sw - 1 - sx } else { sx };
            if dx < 0 || dx >= fb_w as i32 {
                continue;
            }
            let si = (src_row + sx as usize) * 4;
            if spr.rgba[si + 3] == 0 {
                continue;
            }
            let di = (dst_row + dx as usize) * 4;
            if flash_white {
                fb[di] = (spr.rgba[si] as i16 + 70).clamp(0, 255) as u8;
                fb[di + 1] = (spr.rgba[si + 1] as i16 + 38).clamp(0, 255) as u8;
                fb[di + 2] = (spr.rgba[si + 2] as i16 + 38).clamp(0, 255) as u8;
            } else if tint_rgb == (0, 0, 0) {
                fb[di] = spr.rgba[si];
                fb[di + 1] = spr.rgba[si + 1];
                fb[di + 2] = spr.rgba[si + 2];
            } else {
                fb[di] = (spr.rgba[si] as i16 + tint_rgb.0).clamp(0, 255) as u8;
                fb[di + 1] = (spr.rgba[si + 1] as i16 + tint_rgb.1).clamp(0, 255) as u8;
                fb[di + 2] = (spr.rgba[si + 2] as i16 + tint_rgb.2).clamp(0, 255) as u8;
            }
            fb[di + 3] = 255;
        }
    }
}

pub struct AssetCache {
    pub screens: Vec<DecodedRgba>,
    pub sprites: Vec<DecodedRgba>,
}

impl AssetCache {
    pub fn new() -> Self {
        let mut screens = Vec::with_capacity(NUM_BG_SCREENS);
        for sc in &BG_SCREENS {
            screens.push(decode_packed_screen(sc));
        }
        let mut sprites = Vec::with_capacity(NUM_SPRITES);
        for sp in &SPRITES {
            sprites.push(decode_packed_sprite(sp));
        }
        Self { screens, sprites }
    }
}

impl Default for AssetCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Compact crisp 5x7 arcade bitmap font (ASCII 32..95) with 1px black drop shadow.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e],
        '1' => [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e],
        '2' => [0x0e, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1f],
        '3' => [0x1f, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0e],
        '4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        '5' => [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
        '6' => [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e],
        '7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
        '9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c],
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1c, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1c],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'G' => [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1b, 0x11],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '-' => [0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x0c],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '?' => [0x0e, 0x11, 0x02, 0x04, 0x04, 0x00, 0x04],
        '>' => [0x10, 0x08, 0x04, 0x02, 0x04, 0x08, 0x10],
        '+' => [0x00, 0x04, 0x04, 0x1f, 0x04, 0x04, 0x00],
        _ => [0; 7],
    }
}

pub fn measure_text(text: &str, scale: i32) -> i32 {
    (text.chars().count() as i32) * 6 * scale.max(1)
}

pub fn draw_text(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: i32,
    y: i32,
    text: &str,
    scale: i32,
    top_rgb: (u8, u8, u8),
    bot_rgb: (u8, u8, u8),
) {
    let sc = scale.max(1);
    let mut cx = x;
    for ch in text.chars() {
        let rows = glyph_5x7(ch);
        for (ry, &bits) in rows.iter().enumerate() {
            let t = ry as f32 / 6.0;
            let r = (top_rgb.0 as f32 * (1.0 - t) + bot_rgb.0 as f32 * t) as u8;
            let g = (top_rgb.1 as f32 * (1.0 - t) + bot_rgb.1 as f32 * t) as u8;
            let b = (top_rgb.2 as f32 * (1.0 - t) + bot_rgb.2 as f32 * t) as u8;
            for rx in 0..5 {
                if (bits & (1 << (4 - rx))) != 0 {
                    // 1px black drop shadow
                    put_block(fb, fb_w, fb_h, cx + rx * sc + sc, y + (ry as i32) * sc + sc, sc, sc, (12, 12, 18));
                    put_block(fb, fb_w, fb_h, cx + rx * sc, y + (ry as i32) * sc, sc, sc, (r, g, b));
                }
            }
        }
        cx += 6 * sc;
    }
}

pub fn draw_text_centered(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    center_x: i32,
    y: i32,
    text: &str,
    scale: i32,
    top_rgb: (u8, u8, u8),
    bot_rgb: (u8, u8, u8),
) {
    let w = measure_text(text, scale);
    draw_text(fb, fb_w, fb_h, center_x - w / 2, y, text, scale, top_rgb, bot_rgb);
}

#[inline]
pub fn put_block(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rgb: (u8, u8, u8),
) {
    let x0 = x.max(0) as usize;
    let y0 = y.max(0) as usize;
    let x1 = (x + w).min(fb_w as i32).max(0) as usize;
    let y1 = (y + h).min(fb_h as i32).max(0) as usize;
    for py in y0..y1 {
        let row = py * fb_w;
        for px in x0..x1 {
            let di = (row + px) * 4;
            fb[di] = rgb.0;
            fb[di + 1] = rgb.1;
            fb[di + 2] = rgb.2;
            fb[di + 3] = 255;
        }
    }
}

/// Outlined rectangle helper for crisp cartoon-style Simpsons sprites (1px black cel outline).
pub fn draw_cel_rect(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: (u8, u8, u8),
) {
    put_block(fb, fb_w, fb_h, x - 1, y - 1, w + 2, h + 2, (16, 14, 22));
    put_block(fb, fb_w, fb_h, x, y, w, h, fill);
}
