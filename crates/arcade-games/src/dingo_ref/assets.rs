//! Embedded DD2A photorealistic texture & audio bank for Dingo Dash.
//! Decoded once via `OnceLock` with zero runtime file I/O and zero external crates.

use arcade_core::{Canvas, Color};
use std::sync::OnceLock;

static ASSETS_BIN: &[u8] = include_bytes!("dingo_assets.bin");

pub const NUM_IMAGES: usize = 56;
pub const NUM_SOUNDS: usize = 18;

// Backgrounds (0..=6)
pub const IMG_TITLE_BG: usize = 0;
pub const IMG_BG_COASTAL: usize = 1;
pub const IMG_BG_RAINFOREST: usize = 2;
pub const IMG_BG_BEACH: usize = 3;
pub const IMG_BG_SEMIARID: usize = 4;
pub const IMG_BG_DESERT: usize = 5;
pub const IMG_BG_SYDNEY: usize = 6;

// Tiles (7..=26)
pub const IMG_GROUND_COASTAL: usize = 7;
pub const IMG_GROUND_RAINFOREST: usize = 8;
pub const IMG_GROUND_BEACH: usize = 9;
pub const IMG_GROUND_SEMIARID: usize = 10;
pub const IMG_GROUND_DESERT: usize = 11;
pub const IMG_GROUND_SYDNEY: usize = 12;
pub const IMG_ROAD_ASPHALT: usize = 13;
pub const IMG_RAIL_TRACKS: usize = 14;
pub const IMG_PLAT_COASTAL: usize = 15;
pub const IMG_PLAT_RAINFOREST: usize = 16;
pub const IMG_PLAT_BEACH: usize = 17;
pub const IMG_PLAT_SEMIARID: usize = 18;
pub const IMG_PLAT_DESERT: usize = 19;
pub const IMG_PLAT_SYDNEY: usize = 20;
pub const IMG_CLIMB_EUCALYPTUS: usize = 21;
pub const IMG_CLIMB_PALM: usize = 22;
pub const IMG_CLIMB_ROCK: usize = 23;
pub const IMG_CLIMB_SANDSTONE: usize = 24;
pub const IMG_FENCE: usize = 25;
pub const IMG_HOLLOW_LOG: usize = 26;

// Sprites (27..=55)
pub const IMG_DINGO_IDLE: usize = 27;
pub const IMG_DINGO_RUN1: usize = 28;
pub const IMG_DINGO_RUN2: usize = 29;
pub const IMG_DINGO_JUMP: usize = 30;
pub const IMG_DINGO_DASH: usize = 31;
pub const IMG_FOOD_GOANNA: usize = 32;
pub const IMG_FOOD_RABBIT: usize = 33;
pub const IMG_FOOD_ROADKILL: usize = 34;
pub const IMG_ENEMY_KANGAROO: usize = 35;
pub const IMG_ENEMY_EMU: usize = 36;
pub const IMG_ENEMY_CASSOWARY: usize = 37;
pub const IMG_ENEMY_SNAKE: usize = 38;
pub const IMG_ENEMY_FARMER: usize = 39;
pub const IMG_ENEMY_KELPIE: usize = 40;
pub const IMG_ENEMY_EAGLE: usize = 41;
pub const IMG_ENEMY_SHARK: usize = 42;
pub const IMG_ENEMY_CROCODILE: usize = 43;
pub const IMG_ENEMY_BULLDOG: usize = 44;
pub const IMG_ENEMY_CAR: usize = 45;
pub const IMG_ENEMY_TRUCK: usize = 46;
pub const IMG_ENEMY_UTE: usize = 47;
pub const IMG_ENEMY_ROADTRAIN: usize = 48;
pub const IMG_ENEMY_TRAIN: usize = 49;
pub const IMG_BOSS_ALPHA_ROO: usize = 50;
pub const IMG_BOSS_CASSOWARY: usize = 51;
pub const IMG_BOSS_KING_SALTIE: usize = 52;
pub const IMG_BOSS_STATION_UTE: usize = 53;
pub const IMG_BOSS_GHAN: usize = 54;
pub const IMG_BOSS_MEGA_TRUCK: usize = 55;

// Sounds (0..=6 music, 7..=16 SFX)
pub const SND_MUSIC_COASTAL: usize = 0;
pub const SND_MUSIC_RAINFOREST: usize = 1;
pub const SND_MUSIC_BEACH: usize = 2;
pub const SND_MUSIC_SEMIARID: usize = 3;
pub const SND_MUSIC_DESERT: usize = 4;
pub const SND_MUSIC_SYDNEY: usize = 5;
pub const SND_MUSIC_BOSS: usize = 6;
pub const SND_SFX_JUMP: usize = 7;
pub const SND_SFX_DASH: usize = 8;
pub const SND_SFX_EAT: usize = 9;
pub const SND_SFX_BARK: usize = 10;
pub const SND_SFX_HORN: usize = 11;
pub const SND_SFX_HIT: usize = 12;
pub const SND_SFX_STEP: usize = 13;
pub const SND_SFX_BOSS_SLAM: usize = 14;
pub const SND_SFX_TRAIN: usize = 15;
pub const SND_SFX_VICTORY: usize = 16;
pub const SND_MUSIC_MENU: usize = 17;

pub struct Img {
    pub w: usize,
    pub h: usize,
    pub has_alpha: bool,
    /// Straight RGBA8888 bytes (`w * h * 4`).
    pub rgba: Vec<u8>,
}

pub struct SoundClip {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

pub struct AssetBank {
    pub images: Vec<Img>,
    pub sounds: Vec<SoundClip>,
}

fn read_u16(b: &[u8], off: &mut usize) -> u16 {
    let v = u16::from_le_bytes([b[*off], b[*off + 1]]);
    *off += 2;
    v
}

fn read_u32(b: &[u8], off: &mut usize) -> u32 {
    let v = u32::from_le_bytes([b[*off], b[*off + 1], b[*off + 2], b[*off + 3]]);
    *off += 4;
    v
}

fn packbits_decode(encoded: &[u8], total: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(total);
    let mut i = 0usize;
    while i < encoded.len() && out.len() < total {
        let tag = encoded[i];
        i += 1;
        if tag < 0x80 {
            let count = (tag as usize) + 1;
            let end = (i + count).min(encoded.len());
            let take = (total - out.len()).min(end - i);
            out.extend_from_slice(&encoded[i..i + take]);
            i += count;
        } else {
            let count = ((tag - 0x80) as usize) + 2;
            if i >= encoded.len() {
                break;
            }
            let val = encoded[i];
            i += 1;
            let take = (total - out.len()).min(count);
            out.resize(out.len() + take, val);
        }
    }
    out.resize(total, 0);
    out
}

#[inline]
fn ulaw_decode_sample(u_byte: u8) -> f32 {
    let u = !u_byte;
    let sign = if (u & 0x80) != 0 { -1.0f32 } else { 1.0f32 };
    let exp = ((u >> 4) & 0x07) as i32;
    let mant = (u & 0x0F) as i32;
    let t = ((mant << 3) + 0x84) << exp;
    let pcm = (t - 0x84) as f32;
    (sign * pcm / 32768.0).clamp(-1.0, 1.0)
}

pub fn bank() -> &'static AssetBank {
    static BANK: OnceLock<AssetBank> = OnceLock::new();
    BANK.get_or_init(|| {
        let b = ASSETS_BIN;
        assert!(b.len() >= 16 && &b[0..4] == b"DD2A", "invalid dingo_assets.bin header");
        let mut off = 4usize;
        let _ver = read_u32(b, &mut off);
        let num_images = read_u32(b, &mut off) as usize;
        let num_sounds = read_u32(b, &mut off) as usize;
        assert_eq!(num_images, NUM_IMAGES, "unexpected image count in DD2A");
        assert_eq!(num_sounds, NUM_SOUNDS, "unexpected sound count in DD2A");

        let mut images = Vec::with_capacity(num_images);
        for _ in 0..num_images {
            let w = read_u16(b, &mut off) as usize;
            let h = read_u16(b, &mut off) as usize;
            let has_alpha = b[off] != 0;
            let _reserved = b[off + 1];
            off += 2;
            let enc_len = read_u32(b, &mut off) as usize;
            let pal = &b[off..off + 768];
            off += 768;
            let encoded = &b[off..off + enc_len];
            off += enc_len;
            let indices = packbits_decode(encoded, w * h);
            let mut rgba = vec![0u8; w * h * 4];
            for (p, &idx) in indices.iter().enumerate() {
                let o = p * 4;
                if has_alpha && idx == 0 {
                    rgba[o + 3] = 0;
                } else {
                    let po = (idx as usize) * 3;
                    rgba[o] = pal[po];
                    rgba[o + 1] = pal[po + 1];
                    rgba[o + 2] = pal[po + 2];
                    rgba[o + 3] = 255;
                }
            }
            images.push(Img { w, h, has_alpha, rgba });
        }

        let mut sounds = Vec::with_capacity(num_sounds);
        for _ in 0..num_sounds {
            let sr = read_u32(b, &mut off);
            let len = read_u32(b, &mut off) as usize;
            let ulaw = &b[off..off + len];
            off += len;
            let mut samples = Vec::with_capacity(len);
            for &byte in ulaw {
                samples.push(ulaw_decode_sample(byte));
            }
            sounds.push(SoundClip { sample_rate: sr, samples });
        }

        AssetBank { images, sounds }
    })
}

/// Blit an opaque fullscreen background image directly into `canvas`.
pub fn blit_fullscreen(canvas: &mut Canvas, img_id: usize) {
    let img = &bank().images[img_id];
    if img.w == canvas.width && img.h == canvas.height && img.rgba.len() == canvas.pixels.len() {
        canvas.pixels.copy_from_slice(&img.rgba);
        return;
    }
    canvas.blit_rgba(&img.rgba, img.w, img.h);
}

/// Draw an infinitely wrapping mirrored parallax panorama with optional heat-haze row distortion.
pub fn blit_parallax_pano(
    canvas: &mut Canvas,
    img_id: usize,
    scroll_x: f32,
    heat_haze: f32,
    time: f32,
) {
    let img = &bank().images[img_id];
    let cw = canvas.width;
    let ch = canvas.height;
    let sw = img.w;
    let sh = img.h;
    let period = (sw * 2) as i32;
    let base_scroll = scroll_x.floor() as i32;
    let haze_active = heat_haze > 0.01;
    let haze_band_start = (ch * 42) / 100;

    for dy in 0..ch {
        let sy = (dy * sh) / ch;
        let row_src = sy * sw * 4;
        let row_dst = dy * cw * 4;

        let wave_shift = if haze_active && dy >= haze_band_start {
            let t = (dy - haze_band_start) as f32 / ((ch - haze_band_start).max(1) as f32);
            let s = (dy as f32 * 0.11 + time * 5.8).sin()
                + 0.45 * (dy as f32 * 0.23 - time * 9.1).cos();
            (s * t * heat_haze * 5.5).round() as i32
        } else {
            0
        };

        let row_off = (base_scroll + wave_shift).rem_euclid(period);
        for dx in 0..cw {
            let wx = (row_off + dx as i32) % period;
            let sx = if wx < sw as i32 {
                wx as usize
            } else {
                (period - 1 - wx) as usize
            };
            let s_idx = row_src + sx * 4;
            let d_idx = row_dst + dx * 4;
            canvas.pixels[d_idx] = img.rgba[s_idx];
            canvas.pixels[d_idx + 1] = img.rgba[s_idx + 1];
            canvas.pixels[d_idx + 2] = img.rgba[s_idx + 2];
            canvas.pixels[d_idx + 3] = 255;
        }
    }
}

/// Blit a tiled solid block (ground, road, rail, one-way platform, climb wall) in screen space.
pub fn blit_tiled_block(
    canvas: &mut Canvas,
    img_id: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    tile_x: bool,
    tile_y: bool,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let img = &bank().images[img_id];
    let cw = canvas.width as i32;
    let ch = canvas.height as i32;
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(cw);
    let y1 = (y + h).min(ch);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let sw = img.w;
    let sh = img.h;
    let has_alpha = img.has_alpha;

    for dy in y0..y1 {
        let ly = (dy - y) as usize;
        let sy = if tile_y { ly % sh } else { (ly * sh) / (h as usize) };
        let row_src = sy * sw * 4;
        let row_dst = (dy as usize) * canvas.width * 4;
        for dx in x0..x1 {
            let lx = (dx - x) as usize;
            let sx = if tile_x { lx % sw } else { (lx * sw) / (w as usize) };
            let si = row_src + sx * 4;
            if has_alpha && img.rgba[si + 3] == 0 {
                continue;
            }
            let di = row_dst + (dx as usize) * 4;
            canvas.pixels[di] = img.rgba[si];
            canvas.pixels[di + 1] = img.rgba[si + 1];
            canvas.pixels[di + 2] = img.rgba[si + 2];
            canvas.pixels[di + 3] = 255;
        }
    }
}

/// Blit a sprite centered at `(cx, cy)` with sub-pixel bilinear sampling, flip, RGB tint, and alpha.
#[allow(clippy::too_many_arguments)]
pub fn blit_sprite(
    canvas: &mut Canvas,
    img_id: usize,
    cx: f32,
    cy: f32,
    dw: f32,
    dh: f32,
    flip_x: bool,
    tint: [f32; 3],
    alpha: f32,
) {
    if dw <= 1.0 || dh <= 1.0 || alpha <= 0.01 {
        return;
    }
    let img = &bank().images[img_id];
    let cw = canvas.width as i32;
    let ch = canvas.height as i32;
    let x_start_f = cx - dw * 0.5;
    let y_start_f = cy - dh * 0.5;
    let dx0 = (x_start_f.floor() as i32).max(0);
    let dy0 = (y_start_f.floor() as i32).max(0);
    let dx1 = ((cx + dw * 0.5).ceil() as i32).min(cw);
    let dy1 = ((cy + dh * 0.5).ceil() as i32).min(ch);
    if dx0 >= dx1 || dy0 >= dy1 {
        return;
    }

    let sw = img.w;
    let sh = img.h;
    let max_u = (sw - 1) as f32;
    let max_v = (sh - 1) as f32;
    let inv_dw = sw as f32 / dw;
    let inv_dh = sh as f32 / dh;
    let tr = tint[0];
    let tg = tint[1];
    let tb = tint[2];
    let neutral_tint = (tr - 1.0).abs() < 0.02 && (tg - 1.0).abs() < 0.02 && (tb - 1.0).abs() < 0.02;

    for dy in dy0..dy1 {
        let v = (((dy as f32 + 0.5 - y_start_f) * inv_dh) - 0.5).clamp(0.0, max_v);
        let y0 = v.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = v - y0 as f32;
        let row0 = y0 * sw * 4;
        let row1 = y1 * sw * 4;
        let row_dst = (dy as usize) * canvas.width * 4;

        for dx in dx0..dx1 {
            let mut u = ((dx as f32 + 0.5 - x_start_f) * inv_dw) - 0.5;
            if flip_x {
                u = max_u - u;
            }
            u = u.clamp(0.0, max_u);
            let x0 = u.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = u - x0 as f32;

            let p00 = row0 + x0 * 4;
            let p10 = row0 + x1 * 4;
            let p01 = row1 + x0 * 4;
            let p11 = row1 + x1 * 4;

            let a00 = img.rgba[p00 + 3] as f32;
            let a10 = img.rgba[p10 + 3] as f32;
            let a01 = img.rgba[p01 + 3] as f32;
            let a11 = img.rgba[p11 + 3] as f32;
            if a00 == 0.0 && a10 == 0.0 && a01 == 0.0 && a11 == 0.0 {
                continue;
            }

            let w00 = (1.0 - fx) * (1.0 - fy) * a00;
            let w10 = fx * (1.0 - fy) * a10;
            let w01 = (1.0 - fx) * fy * a01;
            let w11 = fx * fy * a11;
            let wsum = w00 + w10 + w01 + w11;
            if wsum < 1.0 {
                continue;
            }

            let inv_w = 1.0 / wsum;
            let mut sr = (img.rgba[p00] as f32 * w00
                + img.rgba[p10] as f32 * w10
                + img.rgba[p01] as f32 * w01
                + img.rgba[p11] as f32 * w11)
                * inv_w;
            let mut sg = (img.rgba[p00 + 1] as f32 * w00
                + img.rgba[p10 + 1] as f32 * w10
                + img.rgba[p01 + 1] as f32 * w01
                + img.rgba[p11 + 1] as f32 * w11)
                * inv_w;
            let mut sb = (img.rgba[p00 + 2] as f32 * w00
                + img.rgba[p10 + 2] as f32 * w10
                + img.rgba[p01 + 2] as f32 * w01
                + img.rgba[p11 + 2] as f32 * w11)
                * inv_w;
            if !neutral_tint {
                sr = (sr * tr).clamp(0.0, 255.0);
                sg = (sg * tg).clamp(0.0, 255.0);
                sb = (sb * tb).clamp(0.0, 255.0);
            }

            let src_a = ((wsum / 255.0) * alpha).clamp(0.0, 1.0);
            let di = row_dst + (dx as usize) * 4;
            if src_a >= 0.985 {
                canvas.pixels[di] = sr as u8;
                canvas.pixels[di + 1] = sg as u8;
                canvas.pixels[di + 2] = sb as u8;
                canvas.pixels[di + 3] = 255;
            } else {
                let inv = 1.0 - src_a;
                canvas.pixels[di] = (canvas.pixels[di] as f32 * inv + sr * src_a) as u8;
                canvas.pixels[di + 1] = (canvas.pixels[di + 1] as f32 * inv + sg * src_a) as u8;
                canvas.pixels[di + 2] = (canvas.pixels[di + 2] as f32 * inv + sb * src_a) as u8;
                canvas.pixels[di + 3] = 255;
            }
        }
    }
}

/// Draw a soft radial elliptical glow (used for Zoomies aura, particles, beacons, food halos).
#[allow(clippy::too_many_arguments)]
pub fn draw_soft_glow(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    r: u8,
    g: u8,
    b: u8,
    max_alpha: f32,
) {
    if rx <= 0.5 || ry <= 0.5 || max_alpha <= 0.01 {
        return;
    }
    let cw = canvas.width as i32;
    let ch = canvas.height as i32;
    let x0 = ((cx - rx).floor() as i32).max(0);
    let y0 = ((cy - ry).floor() as i32).max(0);
    let x1 = ((cx + rx).ceil() as i32).min(cw);
    let y1 = ((cy + ry).ceil() as i32).min(ch);
    let inv_rx = 1.0 / rx;
    let inv_ry = 1.0 / ry;

    for dy in y0..y1 {
        let ny = (dy as f32 + 0.5 - cy) * inv_ry;
        let ny2 = ny * ny;
        if ny2 >= 1.0 {
            continue;
        }
        let row_dst = (dy as usize) * canvas.width * 4;
        for dx in x0..x1 {
            let nx = (dx as f32 + 0.5 - cx) * inv_rx;
            let d2 = nx * nx + ny2;
            if d2 >= 1.0 {
                continue;
            }
            let falloff = (1.0 - d2) * (1.0 - d2);
            let a = (falloff * max_alpha).clamp(0.0, 1.0);
            let inv = 1.0 - a;
            let di = row_dst + (dx as usize) * 4;
            canvas.pixels[di] = (canvas.pixels[di] as f32 * inv + r as f32 * a) as u8;
            canvas.pixels[di + 1] = (canvas.pixels[di + 1] as f32 * inv + g as f32 * a) as u8;
            canvas.pixels[di + 2] = (canvas.pixels[di + 2] as f32 * inv + b as f32 * a) as u8;
            canvas.pixels[di + 3] = 255;
        }
    }
}

/// Draw a warm triangular headlight / flashlight beam cone extending from `(ox, oy)` along `dir_x`.
#[allow(clippy::too_many_arguments)]
pub fn draw_light_cone(
    canvas: &mut Canvas,
    ox: f32,
    oy: f32,
    dir_x: f32,
    length: f32,
    half_spread: f32,
    r: u8,
    g: u8,
    b: u8,
    max_alpha: f32,
) {
    if length <= 2.0 || max_alpha <= 0.01 {
        return;
    }
    let sign = if dir_x >= 0.0 { 1.0 } else { -1.0 };
    let cw = canvas.width as i32;
    let ch = canvas.height as i32;
    let x_a = if sign > 0.0 { ox } else { ox - length };
    let x_b = if sign > 0.0 { ox + length } else { ox };
    let x0 = (x_a.floor() as i32).max(0);
    let x1 = (x_b.ceil() as i32).min(cw);
    let y0 = ((oy - half_spread).floor() as i32).max(0);
    let y1 = ((oy + half_spread).ceil() as i32).min(ch);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for dx in x0..x1 {
        let t = ((dx as f32 - ox) * sign / length).clamp(0.0, 1.0);
        let spread = 6.0 + t * half_spread;
        let len_fade = (1.0 - t) * (1.0 - t * 0.5);
        for dy in y0..y1 {
            let v = (dy as f32 - oy).abs() / spread;
            if v >= 1.0 {
                continue;
            }
            let edge_fade = 1.0 - v * v;
            let a = (len_fade * edge_fade * max_alpha).clamp(0.0, 1.0);
            let di = ((dy as usize) * canvas.width + (dx as usize)) * 4;
            let pr = canvas.pixels[di] as f32 + r as f32 * a;
            let pg = canvas.pixels[di + 1] as f32 + g as f32 * a;
            let pb = canvas.pixels[di + 2] as f32 + b as f32 * a;
            canvas.pixels[di] = pr.min(255.0) as u8;
            canvas.pixels[di + 1] = pg.min(255.0) as u8;
            canvas.pixels[di + 2] = pb.min(255.0) as u8;
            canvas.pixels[di + 3] = 255;
        }
    }
}

/// Draw a dashed glowing line (used for Scent Sense trail guidance).
pub fn draw_dashed_line(
    canvas: &mut Canvas,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Color,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 1.0 {
        return;
    }
    let steps = dist as i32;
    for i in 0..=steps {
        if (i / 8) % 2 == 1 {
            continue;
        }
        let t = i as f32 / dist;
        let px = (x0 + dx * t).round() as i32;
        let py = (y0 + dy * t).round() as i32;
        canvas.set_px(px, py, color);
        canvas.set_px(px, py + 1, color);
    }
}
