//! Embedded photorealistic VS portraits and 6-pose full-body fighter sprites (`GBFA` format).
//! Decoded once into premultiplied RGBA buffers at startup via `OnceLock` with zero
//! external runtime files and zero per-frame heap allocations.

use std::sync::OnceLock;

use super::canvas::{Canvas, SCALE};
use super::game::{attack_window, ActionKind};

static ASSETS_BIN: &[u8] = include_bytes!("fighter_assets.bin");

const NUM_FIGHTERS: usize = 12;
/// Maps ~180px normalized stance cutouts to ~108 game-unit tall fighters (~324 fine px at SCALE=3).
const BASE_FINE_SCALE: f32 = 1.80 * (SCALE as f32 / 3.0);

struct Img {
    w: usize,
    h: usize,
    ax: f32,
    ay: f32,
    /// Distance in source px from anchor `ax` to the fighter's back edge (torso rows),
    /// used to rest rotated knocked-down sprites squarely on the floor.
    back_extent: f32,
    /// Premultiplied RGBA bytes (`w * h * 4`).
    rgba: Vec<u8>,
}

struct AssetBank {
    portraits: Vec<Img>,
    /// `poses[char_id]` is `Some(6 poses)` when embedded, or `None` to fall back to `puppet.rs`.
    poses: Vec<Option<Vec<Img>>>,
}

fn read_u16(b: &[u8], off: &mut usize) -> u16 {
    let v = u16::from_le_bytes([b[*off], b[*off + 1]]);
    *off += 2;
    v
}

fn read_i16(b: &[u8], off: &mut usize) -> i16 {
    let v = i16::from_le_bytes([b[*off], b[*off + 1]]);
    *off += 2;
    v
}

fn read_u32(b: &[u8], off: &mut usize) -> u32 {
    let v = u32::from_le_bytes([b[*off], b[*off + 1], b[*off + 2], b[*off + 3]]);
    *off += 4;
    v
}

fn decode_rle_rgba(b: &[u8], off: &mut usize, w: usize, h: usize, transparent_zero: bool) -> Vec<u8> {
    let pal = &b[*off..*off + 768];
    *off += 768;
    let rle_len = read_u32(b, off) as usize;
    let rle = &b[*off..*off + rle_len];
    *off += rle_len;

    let mut rgba = vec![0u8; w * h * 4];
    let mut dst = 0usize;
    let total = w * h;
    let mut i = 0usize;
    while i + 1 < rle.len() && dst < total {
        let count = rle[i] as usize;
        let idx = rle[i + 1] as usize;
        i += 2;
        if transparent_zero && idx == 0 {
            dst = (dst + count).min(total);
            continue;
        }
        let po = idx * 3;
        let px = [pal[po], pal[po + 1], pal[po + 2], 255];
        let end = (dst + count).min(total);
        while dst < end {
            let o = dst * 4;
            rgba[o..o + 4].copy_from_slice(&px);
            dst += 1;
        }
    }
    rgba
}

fn bank() -> &'static AssetBank {
    static BANK: OnceLock<AssetBank> = OnceLock::new();
    BANK.get_or_init(|| {
        let b = ASSETS_BIN;
        assert!(b.len() >= 12 && &b[0..4] == b"GBFA", "invalid fighter_assets.bin header");
        let mut off = 4;
        let _ver = read_u32(b, &mut off);
        let num = read_u32(b, &mut off) as usize;
        assert_eq!(num, NUM_FIGHTERS, "unexpected fighter count in asset bank");

        let mut portraits = Vec::with_capacity(NUM_FIGHTERS);
        for _ in 0..NUM_FIGHTERS {
            let w = read_u16(b, &mut off) as usize;
            let h = read_u16(b, &mut off) as usize;
            let rgba = decode_rle_rgba(b, &mut off, w, h, false);
            portraits.push(Img { w, h, ax: w as f32 * 0.5, ay: h as f32 * 0.5, back_extent: 0.0, rgba });
        }

        let mut poses = Vec::with_capacity(NUM_FIGHTERS);
        for _ in 0..NUM_FIGHTERS {
            let count = b[off] as usize;
            off += 1;
            if count == 0 {
                poses.push(None);
                continue;
            }
            let mut list = Vec::with_capacity(count);
            for _ in 0..count {
                let w = read_u16(b, &mut off) as usize;
                let h = read_u16(b, &mut off) as usize;
                let ax = read_i16(b, &mut off) as f32;
                let ay = read_i16(b, &mut off) as f32;
                let rgba = decode_rle_rgba(b, &mut off, w, h, true);
                let y0 = (h * 30 / 100).min(h);
                let y1 = (h * 75 / 100).min(h);
                let mut min_u = w as f32;
                for yy in y0..y1 {
                    let row = yy * w * 4;
                    for xx in 0..w {
                        if rgba[row + xx * 4 + 3] > 20 {
                            if (xx as f32) < min_u {
                                min_u = xx as f32;
                            }
                            break;
                        }
                    }
                }
                let back_extent = if min_u < w as f32 {
                    (ax - min_u).clamp(14.0, w as f32 * 0.48)
                } else {
                    (w as f32 * 0.22).max(14.0)
                };
                list.push(Img { w, h, ax, ay, back_extent, rgba });
            }
            poses.push(Some(list));
        }

        AssetBank { portraits, poses }
    })
}

/// Returns true when fighter `char_id` has embedded photorealistic full-body sprites.
pub fn has_sprite(char_id: usize) -> bool {
    bank().poses[char_id % NUM_FIGHTERS].is_some()
}

/// Bilinear premultiplied RGBA sample in source image coordinates.
#[inline]
fn sample_bilinear(img: &Img, u: f32, v: f32) -> [f32; 4] {
    if u < -0.5 || v < -0.5 || u > img.w as f32 - 0.5 || v > img.h as f32 - 0.5 {
        return [0.0; 4];
    }
    let u = u.clamp(0.0, (img.w - 1) as f32);
    let v = v.clamp(0.0, (img.h - 1) as f32);
    let x0 = u.floor() as usize;
    let y0 = v.floor() as usize;
    let x1 = (x0 + 1).min(img.w - 1);
    let y1 = (y0 + 1).min(img.h - 1);
    let fx = u - x0 as f32;
    let fy = v - y0 as f32;

    let p00 = (y0 * img.w + x0) * 4;
    let p10 = (y0 * img.w + x1) * 4;
    let p01 = (y1 * img.w + x0) * 4;
    let p11 = (y1 * img.w + x1) * 4;

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let d = &img.rgba;
    [
        f32::from(d[p00]) * w00 + f32::from(d[p10]) * w10 + f32::from(d[p01]) * w01 + f32::from(d[p11]) * w11,
        f32::from(d[p00 + 1]) * w00 + f32::from(d[p10 + 1]) * w10 + f32::from(d[p01 + 1]) * w01 + f32::from(d[p11 + 1]) * w11,
        f32::from(d[p00 + 2]) * w00 + f32::from(d[p10 + 2]) * w10 + f32::from(d[p01 + 2]) * w01 + f32::from(d[p11 + 2]) * w11,
        f32::from(d[p00 + 3]) * w00 + f32::from(d[p10 + 3]) * w10 + f32::from(d[p01 + 3]) * w01 + f32::from(d[p11 + 3]) * w11,
    ]
}

/// Smoothly blits a photorealistic VS portrait into `(x, y, w, h)` in game units.
pub fn draw_portrait(cv: &mut Canvas, char_id: usize, x: i32, y: i32, w: i32, h: i32, flip: bool) {
    let img = &bank().portraits[char_id % NUM_FIGHTERS];
    let (x0, y0) = (x * SCALE, y * SCALE);
    let (pw, ph) = (w * SCALE, h * SCALE);
    if pw <= 0 || ph <= 0 {
        return;
    }
    let sx = (img.w - 1) as f32 / (pw - 1).max(1) as f32;
    let sy = (img.h - 1) as f32 / (ph - 1).max(1) as f32;

    let dy0 = y0.max(0);
    let dy1 = (y0 + ph).min(cv.h);
    let dx0 = x0.max(0);
    let dx1 = (x0 + pw).min(cv.w);

    for dy in dy0..dy1 {
        let v = (dy - y0) as f32 * sy;
        let row_off = (dy * cv.w) as usize * 4;
        for dx in dx0..dx1 {
            let local_x = (dx - x0) as f32;
            let u = if flip {
                (img.w - 1) as f32 - local_x * sx
            } else {
                local_x * sx
            };
            let s = sample_bilinear(img, u, v);
            let o = row_off + dx as usize * 4;
            cv.fb[o] = s[0].clamp(0.0, 255.0) as u8;
            cv.fb[o + 1] = s[1].clamp(0.0, 255.0) as u8;
            cv.fb[o + 2] = s[2].clamp(0.0, 255.0) as u8;
            cv.fb[o + 3] = 255;
        }
    }
}

/// Renders one fighter sprite pose anchored at `(x, floor_y)` in game units with optional
/// scaling, rotation about the pivot center, and horizontal flip.
#[allow(clippy::too_many_arguments)]
pub fn draw_fighter_pose(
    cv: &mut Canvas,
    char_id: usize,
    pose_idx: usize,
    x: f32,
    floor_y: f32,
    scale_x: f32,
    scale_y: f32,
    rot: f32,
    flip: bool,
) {
    draw_fighter_pose_ex(cv, char_id, pose_idx, x, floor_y, scale_x, scale_y, rot, flip, 0.0);
}

/// Renders a knocked-down fighter lying flat with their back resting squarely on `floor_y`.
pub fn draw_fighter_knocked_down(
    cv: &mut Canvas,
    char_id: usize,
    x: f32,
    floor_y: f32,
    flip: bool,
) {
    let has_flat_ko = bank().poses[char_id % NUM_FIGHTERS]
        .as_ref()
        .is_some_and(|list| list.len() >= 7);
    if has_flat_ko {
        draw_fighter_pose_ex(cv, char_id, 6, x, floor_y, 1.0, 1.0, 0.0, flip, 0.0);
    } else {
        let rot = if flip { 1.54 } else { -1.54 };
        draw_fighter_pose_ex(cv, char_id, 5, x, floor_y, 1.0, 1.0, rot, flip, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_fighter_pose_ex(
    cv: &mut Canvas,
    char_id: usize,
    pose_idx: usize,
    x: f32,
    floor_y: f32,
    scale_x: f32,
    scale_y: f32,
    rot: f32,
    flip: bool,
    ground_snap: f32,
) {
    let Some(list) = bank().poses[char_id % NUM_FIGHTERS].as_ref() else {
        return;
    };
    let img = &list[pose_idx % list.len()];
    let s = SCALE as f32;
    let fx = BASE_FINE_SCALE * scale_x.max(0.05);
    let fy = BASE_FINE_SCALE * scale_y.max(0.05);
    let anchor_dx = x * s;
    let anchor_dy = floor_y * s;

    let (sin_r, cos_r) = rot.sin_cos();
    let dir = if flip { -1.0_f32 } else { 1.0_f32 };

    // Pivot sits at mid-height of the sprite when rotated (for jumps/knockdowns), otherwise feet.
    let (piv_u, piv_v) = if rot.abs() > 0.01 {
        (img.ax, img.h as f32 * 0.55)
    } else {
        (img.ax, img.ay)
    };
    let piv_world_x = anchor_dx + (piv_u - img.ax) * fx * dir;
    let piv_y_normal = anchor_dy + (piv_v - img.ay) * fy;
    let piv_y_flat = anchor_dy - img.back_extent * fx;
    let snap = ground_snap.clamp(0.0, 1.0);
    let piv_world_y = piv_y_normal + (piv_y_flat - piv_y_normal) * snap;

    // Conservative screen-space bounding box of transformed image corners.
    let corners = [
        (0.0, 0.0),
        (img.w as f32, 0.0),
        (img.w as f32, img.h as f32),
        (0.0, img.h as f32),
    ];
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (cu, cv_) in corners {
        let lx = (cu - piv_u) * fx * dir;
        let ly = (cv_ - piv_v) * fy;
        let wx = piv_world_x + lx * cos_r - ly * sin_r;
        let wy = piv_world_y + lx * sin_r + ly * cos_r;
        min_x = min_x.min(wx);
        min_y = min_y.min(wy);
        max_x = max_x.max(wx);
        max_y = max_y.max(wy);
    }

    let dx0 = (min_x.floor() as i32 - 1).max(0);
    let dy0 = (min_y.floor() as i32 - 1).max(0);
    let dx1 = (max_x.ceil() as i32 + 1).min(cv.w);
    let dy1 = (max_y.ceil() as i32 + 1).min(cv.h);
    if dx1 <= dx0 || dy1 <= dy0 {
        return;
    }

    let inv_fx = 1.0 / fx;
    let inv_fy = 1.0 / fy;

    for dy in dy0..dy1 {
        let wy = dy as f32 + 0.5 - piv_world_y;
        let row_off = (dy * cv.w) as usize * 4;
        for dx in dx0..dx1 {
            let wx = dx as f32 + 0.5 - piv_world_x;
            let lx = wx * cos_r + wy * sin_r;
            let ly = -wx * sin_r + wy * cos_r;
            let u = piv_u + lx * inv_fx * dir;
            let v = piv_v + ly * inv_fy;
            let src = sample_bilinear(img, u, v);
            let a = src[3] * (1.0 / 255.0);
            if a <= 0.01 {
                continue;
            }
            let o = row_off + dx as usize * 4;
            let inv_a = 1.0 - a;
            // Premultiplied over-compositing onto framebuffer.
            cv.fb[o] = (src[0] + f32::from(cv.fb[o]) * inv_a).clamp(0.0, 255.0) as u8;
            cv.fb[o + 1] = (src[1] + f32::from(cv.fb[o + 1]) * inv_a).clamp(0.0, 255.0) as u8;
            cv.fb[o + 2] = (src[2] + f32::from(cv.fb[o + 2]) * inv_a).clamp(0.0, 255.0) as u8;
            cv.fb[o + 3] = 255;
        }
    }
}

/// Renders an animated fighter matching every `ActionKind` to the 6 photorealistic poses
/// with fluid breathing, lunge, crouch, somersault, spin-kick, and knockdown motion.
#[allow(clippy::too_many_arguments)]
pub fn draw_fighter(
    cv: &mut Canvas,
    char_id: usize,
    action: ActionKind,
    anim_tick: u32,
    action_timer: u16,
    action_total: u16,
    airborne: bool,
    vx: f32,
    vy: f32,
    x: f32,
    floor_y: f32,
    flip: bool,
) {
    let dir = if flip { -1.0_f32 } else { 1.0_f32 };
    let elapsed = f32::from(action_total.saturating_sub(action_timer));
    let mut pose = 0usize;
    let mut ox = 0.0_f32;
    let mut oy = 0.0_f32;
    let mut sx = 1.0_f32;
    let mut sy = 1.0_f32;
    let mut rot = 0.0_f32;
    let mut ground_snap = 0.0_f32;
    let mut f = flip;

    let strike_pose = |atk_pose: usize, lunge: f32| -> (usize, f32, f32) {
        let (from, to) = attack_window(action).unwrap_or((0, action_total));
        let (from_f, to_f) = (f32::from(from), f32::from(to));
        if elapsed < from_f {
            (0, -dir * lunge * 0.35, 1.0)
        } else if elapsed <= to_f {
            (atk_pose, dir * lunge, 1.03)
        } else {
            (0, 0.0, 1.0)
        }
    };

    match action {
        ActionKind::Idle => {
            let breath = (anim_tick as f32 * 0.14).sin();
            sy = 1.0 + breath * 0.015;
            sx = 1.0 - breath * 0.008;
        }
        ActionKind::WalkFwd | ActionKind::WalkBack => {
            pose = if (anim_tick / 7) % 2 == 0 { 0 } else { 1 };
            oy = if (anim_tick / 7) % 2 == 1 { -2.2 } else { 0.0 };
            rot = if action == ActionKind::WalkFwd { dir * 0.05 } else { -dir * 0.04 };
        }
        ActionKind::Crouch => {
            pose = 1;
            sy = 0.72;
            sx = 1.10;
        }
        ActionKind::BlockStand => {
            pose = 1;
            ox = -dir * 3.0;
            rot = -dir * 0.08;
        }
        ActionKind::BlockCrouch => {
            pose = 1;
            sy = 0.70;
            sx = 1.12;
            ox = -dir * 3.0;
        }
        ActionKind::PunchLight => {
            let (p, dx, s_x) = strike_pose(2, 4.0);
            pose = p;
            ox = dx;
            sx = s_x;
        }
        ActionKind::PunchMed => {
            let (p, dx, s_x) = strike_pose(2, 8.0);
            pose = p;
            ox = dx;
            sx = s_x;
        }
        ActionKind::PunchHeavy => {
            let (p, dx, s_x) = strike_pose(2, 13.0);
            pose = p;
            ox = dx;
            sx = s_x * 1.03;
        }
        ActionKind::CrouchPunch => {
            let (p, dx, s_x) = strike_pose(2, 8.0);
            pose = p;
            ox = dx;
            sx = s_x;
            sy = 0.74;
        }
        ActionKind::KickLight => {
            let (p, dx, s_x) = strike_pose(3, 4.0);
            pose = p;
            ox = dx;
            sx = s_x;
        }
        ActionKind::KickMed => {
            let (p, dx, s_x) = strike_pose(3, 8.0);
            pose = p;
            ox = dx;
            sx = s_x;
        }
        ActionKind::KickHeavy => {
            let (p, dx, s_x) = strike_pose(3, 12.0);
            pose = p;
            ox = dx;
            sx = s_x * 1.04;
        }
        ActionKind::CrouchKick => {
            let (p, dx, s_x) = strike_pose(3, 12.0);
            pose = p;
            ox = dx;
            sx = s_x * 1.06;
            sy = 0.64;
            oy = 4.0;
        }
        ActionKind::Fireball => {
            if elapsed < 8.0 {
                pose = 0;
                ox = -dir * 6.0;
                rot = -dir * 0.12;
            } else {
                pose = 2;
                ox = dir * 10.0;
                sx = 1.06;
            }
        }
        ActionKind::Jump => {
            if !airborne {
                pose = 1;
                sy = 0.78;
                sx = 1.08;
            } else {
                pose = 4;
                if vx.abs() > 0.3 && vy.abs() < 8.0 {
                    let spin = ((8.0 - vy) / 16.0).clamp(0.0, 1.0) * std::f32::consts::TAU;
                    rot = spin * if (vx > 0.0) != flip { 1.0 } else { -1.0 };
                }
            }
        }
        ActionKind::JumpPunch => {
            pose = 2;
            rot = dir * 0.25;
        }
        ActionKind::JumpKick => {
            pose = 3;
            rot = dir * 0.16;
        }
        ActionKind::Uppercut => {
            pose = 4;
            sy = 1.08;
        }
        ActionKind::SpinKick => {
            pose = 3;
            if (anim_tick / 4) % 2 == 1 {
                f = !flip;
            }
        }
        ActionKind::HitStun => {
            pose = 5;
            ox = -dir * (4.0 + (anim_tick % 2) as f32 * 2.5);
        }
        ActionKind::AirKnockback => {
            let t = (elapsed / 18.0).clamp(0.0, 1.0);
            pose = 5;
            rot = -dir * (0.45 + 1.05 * t);
            ground_snap = if vy > 0.0 {
                (t * 0.85).clamp(0.0, 0.85)
            } else {
                t * 0.25
            };
        }
        ActionKind::KnockedDown => {
            pose = 6;
            rot = 0.0;
            ground_snap = 0.0;
            if elapsed < 8.0 {
                oy = -((elapsed / 8.0 * std::f32::consts::PI).sin() * 5.0);
            }
            if elapsed < 3.0 {
                let s_t = 1.0 - elapsed / 3.0;
                sy = 1.0 - 0.06 * s_t;
                sx = 1.0 + 0.03 * s_t;
            }
        }
        ActionKind::Victory => {
            if (anim_tick / 18) % 2 == 0 {
                pose = 4;
                oy = -4.0;
            } else {
                pose = 0;
            }
        }
    }

    draw_fighter_pose_ex(cv, char_id, pose, x + ox, floor_y + oy, sx, sy, rot, f, ground_snap);
}
