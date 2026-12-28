#![allow(dead_code, unused_imports, clippy::all)]
//! Runtime decoders & rendering helpers for the embedded Mortal Kombat II graphics assets.
//! Zero external files or ROMs are accessed at runtime.

use crate::mk_ref::assets_bg::{PackedScreen, BG_DATA, NUM_STAGES, STAGES, UI_SCREENS};
use crate::mk_ref::assets_spr::{
    AnimSeq, ANIM_FRAME_IDS, FIGHTER_ANIMS, FIGHTER_PALS_P1, FIGHTER_PALS_P2, NUM_ANIM_SLOTS,
    NUM_FIGHTERS, SPRITE_FRAMES, SPRITE_RLE_DATA,
};
use crate::mk_ref::assets_ui::{
    FontGlyph, UiSprite, FONT_LARGE_GLYPHS, FONT_LARGE_ROWS, FONT_SMALL_GLYPHS, FONT_SMALL_ROWS,
    UI_DATA, UI_SPRITES,
};

#[derive(Clone, Debug)]
pub struct DecodedRgba {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct DecodedIndexedFrame {
    pub width: usize,
    pub height: usize,
    pub anchor_x: i32,
    pub anchor_y: i32,
    pub pixels: Vec<u8>,
}

/// Optional palette tint for special MK2 visual effects (frozen ice, shadow trail, fatality burn).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteTint {
    Normal,
    Frozen,
    HitFlash,
    ShadowGreen,
    ShadowBlue,
    Charred,
}

/// Decodes a `PackedScreen` (256-color RGB palette + RLE pixel stream) into RGBA bytes.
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

/// Decodes an indexed UI sprite (`UiSprite`, color 0 = transparent) into RGBA bytes.
pub fn decode_ui_sprite(id: usize) -> DecodedRgba {
    let spr: &UiSprite = &UI_SPRITES[id];
    let w = spr.width as usize;
    let h = spr.height as usize;
    let nc = spr.num_colors as usize;
    let pal = &UI_DATA[spr.pal_offset..spr.pal_offset + nc * 3];
    let rle = &UI_DATA[spr.rle_offset..spr.rle_offset + spr.rle_len];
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

/// Decodes a deduplicated fighter sprite frame into 0..63 palette indices.
pub fn decode_sprite_frame(frame_id: usize) -> DecodedIndexedFrame {
    let meta = &SPRITE_FRAMES[frame_id];
    let w = meta.width as usize;
    let h = meta.height as usize;
    let rle = &SPRITE_RLE_DATA[meta.rle_offset..meta.rle_offset + meta.rle_len];
    let mut pixels = vec![0u8; w * h];
    let mut out_px = 0usize;
    let total_px = w * h;
    let mut i = 0usize;
    while i + 1 < rle.len() && out_px < total_px {
        let count = rle[i] as usize;
        let val = rle[i + 1];
        i += 2;
        let end = (out_px + count).min(total_px);
        if val != 0 {
            pixels[out_px..end].fill(val);
        }
        out_px = end;
    }
    DecodedIndexedFrame {
        width: w,
        height: h,
        anchor_x: meta.anchor_x as i32,
        anchor_y: meta.anchor_y as i32,
        pixels,
    }
}

/// Cached decoded asset bank held by the game engine for instant 60 FPS blitting.
pub struct AssetCache {
    pub stages: Vec<DecodedRgba>,
    pub ui_screens: Vec<DecodedRgba>,
    pub ui_sprites: Vec<DecodedRgba>,
    pub frames: Vec<Option<DecodedIndexedFrame>>,
}

impl AssetCache {
    pub fn new() -> Self {
        let mut stages = Vec::with_capacity(NUM_STAGES);
        for st in &STAGES {
            stages.push(decode_packed_screen(st));
        }
        let mut ui_screens = Vec::with_capacity(UI_SCREENS.len());
        for sc in &UI_SCREENS {
            ui_screens.push(decode_packed_screen(sc));
        }
        let mut ui_sprites = Vec::with_capacity(UI_SPRITES.len());
        for id in 0..UI_SPRITES.len() {
            ui_sprites.push(decode_ui_sprite(id));
        }
        Self {
            stages,
            ui_screens,
            ui_sprites,
            frames: vec![None; SPRITE_FRAMES.len()],
        }
    }

    pub fn get_frame(&mut self, frame_id: usize) -> &DecodedIndexedFrame {
        let fid = frame_id.min(self.frames.len() - 1);
        if self.frames[fid].is_none() {
            self.frames[fid] = Some(decode_sprite_frame(fid));
        }
        self.frames[fid].as_ref().unwrap()
    }
}

impl Default for AssetCache {
    fn default() -> Self {
        Self::new()
    }
}

pub fn get_anim_frame_id(fighter_id: usize, anim_slot: usize, step: usize) -> usize {
    let cid = fighter_id.min(NUM_FIGHTERS - 1);
    let slot = anim_slot.min(NUM_ANIM_SLOTS - 1);
    let seq: AnimSeq = FIGHTER_ANIMS[cid][slot];
    if seq.count == 0 {
        return 0;
    }
    let idx = seq.start as usize + (step % seq.count as usize);
    ANIM_FRAME_IDS[idx] as usize
}

pub fn get_anim_len(fighter_id: usize, anim_slot: usize) -> usize {
    let cid = fighter_id.min(NUM_FIGHTERS - 1);
    let slot = anim_slot.min(NUM_ANIM_SLOTS - 1);
    FIGHTER_ANIMS[cid][slot].count.max(1) as usize
}

/// Blits an RGBA sprite onto the framebuffer with alpha-key transparency.
pub fn blit_rgba(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    src: &DecodedRgba,
    dst_x: i32,
    dst_y: i32,
) {
    let sw = src.width as i32;
    let sh = src.height as i32;
    for sy in 0..sh {
        let ty = dst_y + sy;
        if ty < 0 || ty >= fb_h as i32 {
            continue;
        }
        let srow = sy as usize * src.width;
        let drow = ty as usize * fb_w;
        for sx in 0..sw {
            let tx = dst_x + sx;
            if tx < 0 || tx >= fb_w as i32 {
                continue;
            }
            let si = (srow + sx as usize) * 4;
            if src.rgba[si + 3] == 0 {
                continue;
            }
            let di = (drow + tx as usize) * 4;
            fb[di] = src.rgba[si];
            fb[di + 1] = src.rgba[si + 1];
            fb[di + 2] = src.rgba[si + 2];
            fb[di + 3] = 255;
        }
    }
}

/// Blits a fighter frame anchored at `(foot_x, foot_y)` (bottom-center of fighter's stance),
/// supporting horizontal flip, P1/P2 palettes, and MK2 visual tints.
pub fn blit_fighter_frame(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    frame: &DecodedIndexedFrame,
    fighter_id: usize,
    use_p2_pal: bool,
    origin_x: i32,
    origin_y: i32,
    flip_x: bool,
    tint: PaletteTint,
    alpha_blend: u8,
) {
    let cid = fighter_id.min(NUM_FIGHTERS - 1);
    let pal = if use_p2_pal {
        &FIGHTER_PALS_P2[cid]
    } else {
        &FIGHTER_PALS_P1[cid]
    };

    let fw = frame.width as i32;
    let fh = frame.height as i32;
    let top_y = origin_y + frame.anchor_y;

    for sy in 0..fh {
        let ty = top_y + sy;
        if ty < 0 || ty >= fb_h as i32 {
            continue;
        }
        let srow = sy as usize * frame.width;
        let drow = ty as usize * fb_w;
        for sx in 0..fw {
            let c = frame.pixels[srow + sx as usize] as usize;
            if c == 0 || c >= 64 {
                continue;
            }
            let tx = if flip_x {
                origin_x - frame.anchor_x - sx
            } else {
                origin_x + frame.anchor_x + sx
            };
            if tx < 0 || tx >= fb_w as i32 {
                continue;
            }
            let mut r = pal[c * 3];
            let mut g = pal[c * 3 + 1];
            let mut b = pal[c * 3 + 2];

            match tint {
                PaletteTint::Normal => {}
                PaletteTint::Frozen => {
                    let lum = (r as u16 * 3 + g as u16 * 6 + b as u16) / 10;
                    r = (lum / 3).min(255) as u8;
                    g = ((lum * 3) / 4 + 55).min(255) as u8;
                    b = (lum + 110).min(255) as u8;
                }
                PaletteTint::HitFlash => {
                    r = r.saturating_add(110);
                    g = g.saturating_add(70);
                    b = b.saturating_add(70);
                }
                PaletteTint::ShadowGreen => {
                    r = r / 4;
                    g = g.saturating_add(100);
                    b = b / 3;
                }
                PaletteTint::ShadowBlue => {
                    r = r / 4;
                    g = (g / 2).saturating_add(60);
                    b = b.saturating_add(120);
                }
                PaletteTint::Charred => {
                    let lum = (r as u16 + g as u16 + b as u16) / 6;
                    r = (lum + 60).min(255) as u8;
                    g = (lum / 2).min(255) as u8;
                    b = (lum / 4).min(255) as u8;
                }
            }

            let di = (drow + tx as usize) * 4;
            if alpha_blend == 255 {
                fb[di] = r;
                fb[di + 1] = g;
                fb[di + 2] = b;
                fb[di + 3] = 255;
            } else {
                let a = alpha_blend as u16;
                let ia = 255 - a;
                fb[di] = ((r as u16 * a + fb[di] as u16 * ia) / 255) as u8;
                fb[di + 1] = ((g as u16 * a + fb[di + 1] as u16 * ia) / 255) as u8;
                fb[di + 2] = ((b as u16 * a + fb[di + 2] as u16 * ia) / 255) as u8;
                fb[di + 3] = 255;
            }
        }
    }
}

/// Measures width in pixels of a string rendered in either the small (8pt) or large (15pt) MK2 arcade font.
pub fn measure_mk_text(text: &str, large: bool) -> i32 {
    let glyphs: &[FontGlyph] = if large {
        &FONT_LARGE_GLYPHS
    } else {
        &FONT_SMALL_GLYPHS
    };
    let space_w = if large { 7 } else { 4 };
    let kern = if large { 1 } else { 1 };
    let mut x = 0i32;
    for ch in text.chars() {
        let uc = ch.to_ascii_uppercase() as u32;
        if uc == b' ' as u32 {
            x += space_w;
        } else if uc >= 33 && (uc - 33) < glyphs.len() as u32 {
            let g = glyphs[(uc - 33) as usize];
            x += if g.width > 0 { g.width as i32 + kern } else { space_w };
        } else {
            x += space_w;
        }
    }
    x
}

/// Draws a string using the extracted authentic Mortal Kombat II arcade bitmap fonts
/// with a vertical color gradient and 1px dark drop shadow.
pub fn draw_mk_text(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    mut x: i32,
    y: i32,
    text: &str,
    large: bool,
    top_rgb: (u8, u8, u8),
    bot_rgb: (u8, u8, u8),
) {
    let (glyphs, rows): (&[FontGlyph], &[u32]) = if large {
        (&FONT_LARGE_GLYPHS, FONT_LARGE_ROWS)
    } else {
        (&FONT_SMALL_GLYPHS, FONT_SMALL_ROWS)
    };
    let space_w = if large { 7 } else { 4 };
    let kern = 1;

    for ch in text.chars() {
        let uc = ch.to_ascii_uppercase() as u32;
        if uc == b' ' as u32 {
            x += space_w;
            continue;
        }
        if uc < 33 || (uc - 33) >= glyphs.len() as u32 {
            x += space_w;
            continue;
        }
        let g = glyphs[(uc - 33) as usize];
        if g.width == 0 || g.height == 0 {
            x += space_w;
            continue;
        }
        let gw = g.width as i32;
        let gh = g.height as i32;
        let line_h = if large { 15 } else { 8 };
        let y_off = if ch == '-' || ch == ':' {
            (line_h - gh) / 2
        } else if ch == '.' || ch == ',' {
            (line_h - gh).max(0)
        } else {
            0
        };
        let rstart = g.row_start as usize;

        // 1px shadow pass
        for gy in 0..gh {
            let mask = rows[rstart + gy as usize];
            let sy = y + y_off + gy + 1;
            if sy < 0 || sy >= fb_h as i32 {
                continue;
            }
            for gx in 0..gw {
                if (mask & (1u32 << gx)) != 0 {
                    let sx = x + gx + 1;
                    if sx >= 0 && sx < fb_w as i32 {
                        let di = (sy as usize * fb_w + sx as usize) * 4;
                        fb[di] = 8;
                        fb[di + 1] = 6;
                        fb[di + 2] = 10;
                        fb[di + 3] = 255;
                    }
                }
            }
        }

        // Foreground gradient pass
        for gy in 0..gh {
            let mask = rows[rstart + gy as usize];
            let sy = y + y_off + gy;
            if sy < 0 || sy >= fb_h as i32 {
                continue;
            }
            let t = if gh > 1 {
                (gy as f32) / ((gh - 1) as f32)
            } else {
                0.0
            };
            let r = (top_rgb.0 as f32 * (1.0 - t) + bot_rgb.0 as f32 * t) as u8;
            let gr = (top_rgb.1 as f32 * (1.0 - t) + bot_rgb.1 as f32 * t) as u8;
            let b = (top_rgb.2 as f32 * (1.0 - t) + bot_rgb.2 as f32 * t) as u8;
            for gx in 0..gw {
                if (mask & (1u32 << gx)) != 0 {
                    let sx = x + gx;
                    if sx >= 0 && sx < fb_w as i32 {
                        let di = (sy as usize * fb_w + sx as usize) * 4;
                        fb[di] = r;
                        fb[di + 1] = gr;
                        fb[di + 2] = b;
                        fb[di + 3] = 255;
                    }
                }
            }
        }
        x += gw + kern;
    }
}

pub fn draw_mk_text_centered(
    fb: &mut [u8],
    fb_w: usize,
    fb_h: usize,
    center_x: i32,
    y: i32,
    text: &str,
    large: bool,
    top_rgb: (u8, u8, u8),
    bot_rgb: (u8, u8, u8),
) {
    let w = measure_mk_text(text, large);
    draw_mk_text(fb, fb_w, fb_h, center_x - w / 2, y, text, large, top_rgb, bot_rgb);
}
