//! Fighters are jointed figures. A pose places the hips, chest, hands and feet; the
//! body is built from sculpted athletic volumes and outfit-specific layers, and every
//! pixel is shaded with heroic comic/arcade cel-wrap lighting, material highlights,
//! warm subsurface skin shadows, trailing rim light, and crisp ink outlines.

use std::cell::RefCell;

use super::canvas::{mix, noise, shade, Canvas, Rgb, SCALE};
use super::roster::{Hair, Look, Outfit};

/// Joint positions in pixels from the point between the feet: +x forward, +y up.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub hip: (f32, f32),
    pub chest: (f32, f32),
    pub hand_f: (f32, f32),
    pub hand_b: (f32, f32),
    pub foot_f: (f32, f32),
    pub foot_b: (f32, f32),
    /// Turns the whole figure about its hips, in quarter turns (positive = backwards).
    pub turn: f32,
}

macro_rules! pose {
    ($hx:expr, $hy:expr; $cx:expr, $cy:expr; $ax:expr, $ay:expr; $bx:expr, $by:expr; $fx:expr, $fy:expr; $gx:expr, $gy:expr) => {
        Pose {
            hip: ($hx as f32, $hy as f32), chest: ($cx as f32, $cy as f32),
            hand_f: ($ax as f32, $ay as f32), hand_b: ($bx as f32, $by as f32),
            foot_f: ($fx as f32, $fy as f32), foot_b: ($gx as f32, $gy as f32), turn: 0.0,
        }
    };
}

pub const STANCE: Pose = pose!(0, 46; 3, 72; 22, 70; 8, 66; 15, 0; -15, 0);
pub const BREATHE: Pose = pose!(0, 44; 2, 70; 21, 67; 7, 64; 15, 0; -15, 0);
pub const STEP_A: Pose = pose!(2, 47; 6, 73; 24, 69; 10, 65; 25, 0; -10, 0);
pub const STEP_B: Pose = pose!(0, 48; 3, 74; 22, 72; 8, 68; 5, 4; -6, 0);
pub const CROUCH: Pose = pose!(-2, 24; 4, 48; 22, 46; 9, 43; 18, 0; -16, 0);
pub const BLOCK: Pose = pose!(-3, 45; -4, 71; 13, 82; 10, 68; 13, 0; -17, 0);
pub const BLOCK_LOW: Pose = pose!(-4, 24; -2, 48; 14, 58; 11, 45; 16, 0; -17, 0);
pub const JAB_READY: Pose = pose!(0, 46; 2, 72; 12, 68; 6, 66; 15, 0; -15, 0);
pub const JAB: Pose = pose!(3, 46; 8, 72; 48, 74; 4, 64; 18, 0; -15, 0);
pub const STRAIGHT_READY: Pose = pose!(-4, 45; -6, 70; 4, 66; -18, 68; 15, 0; -16, 0);
pub const STRAIGHT: Pose = pose!(6, 43; 16, 68; 58, 70; -2, 58; 26, 0; -18, 0);
pub const HAYMAKER_READY: Pose = pose!(-7, 42; -14, 66; 2, 62; -34, 76; 14, 0; -20, 0);
pub const HAYMAKER: Pose = pose!(12, 40; 26, 62; 68, 62; -6, 54; 34, 0; -18, 0);
pub const SHIN_READY: Pose = pose!(-2, 47; -2, 73; 18, 70; 4, 66; 14, 18; -12, 0);
pub const SHIN: Pose = pose!(-3, 47; -8, 72; 14, 72; -2, 66; 48, 30; -8, 0);
pub const ROUNDHOUSE_READY: Pose = pose!(-2, 48; -6, 73; 14, 74; -14, 66; 14, 44; -4, 0);
pub const MID_KICK: Pose = pose!(-4, 48; -16, 71; 6, 68; -26, 64; 52, 56; -4, 0);
pub const HIGH_KICK: Pose = pose!(-4, 48; -22, 66; 0, 62; -36, 56; 50, 82; -6, 0);
pub const LOW_PUNCH: Pose = pose!(0, 24; 9, 48; 50, 42; 4, 40; 20, 0; -16, 0);
pub const SWEEP_READY: Pose = pose!(-4, 22; -6, 46; 10, 44; -18, 40; 18, 2; -16, 0);
pub const SWEEP: Pose = pose!(-10, 17; -22, 38; -6, 38; -36, 8; 58, 4; -14, 0);
pub const PREJUMP: Pose = pose!(0, 32; 8, 55; 18, 42; -4, 40; 14, 0; -14, 0);
pub const AIR: Pose = pose!(0, 50; 2, 76; 18, 72; -12, 70; 14, 20; -10, 8);
pub const TUCK: Pose = pose!(0, 48; 6, 70; 20, 56; 4, 54; 18, 32; 4, 26);
pub const AIR_PUNCH: Pose = pose!(0, 50; 8, 74; 46, 50; -14, 78; 10, 24; -18, 22);
pub const AIR_KICK: Pose = pose!(-4, 52; -16, 74; 2, 70; -28, 72; 46, 26; -8, 32);
pub const CAST_READY: Pose = pose!(-6, 40; -10, 64; -14, 50; -18, 54; 18, 0; -20, 0);
pub const CAST: Pose = pose!(4, 40; 12, 62; 48, 58; 44, 50; 30, 0; -22, 0);
pub const UPPER_READY: Pose = pose!(2, 28; 10, 50; 16, 30; -6, 44; 18, 0; -14, 0);
pub const UPPER: Pose = pose!(4, 52; 8, 80; 20, 118; -10, 58; 14, 26; -6, 6);
pub const CYCLONE: Pose = pose!(0, 52; -4, 76; 24, 76; -28, 76; 46, 54; -6, 28);
pub const FLINCH: Pose = pose!(-6, 44; -18, 66; 4, 56; -30, 58; 12, 0; -18, 0);
pub const TUMBLE: Pose = Pose { turn: 0.75, ..pose!(0, 40; -4, 66; 18, 88; -22, 84; 16, 8; -2, 2) };
pub const DOWN: Pose = Pose { turn: 1.0, ..pose!(-4, 9; -4, 35; -6, 18; -7, 46; -5, -40; -7, -36) };
pub const CHEER: Pose = pose!(0, 48; 0, 75; 14, 118; -12, 56; 14, 0; -14, 0);
pub const CHEER_B: Pose = pose!(0, 47; 0, 74; 20, 112; -12, 56; 14, 0; -14, 0);

pub fn lerp(a: Pose, b: Pose, t: f32) -> Pose {
    let t = t.clamp(0.0, 1.0);
    let m = |p: (f32, f32), q: (f32, f32)| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
    Pose {
        hip: m(a.hip, b.hip),
        chest: m(a.chest, b.chest),
        hand_f: m(a.hand_f, b.hand_f),
        hand_b: m(a.hand_b, b.hand_b),
        foot_f: m(a.foot_f, b.foot_f),
        foot_b: m(a.foot_b, b.foot_b),
        turn: a.turn + (b.turn - a.turn) * t,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mat {
    Skin,
    Cloth,
    Leather,
    Hair,
    Metal,
    /// Flat detail such as eyes, irises, brows, and ink lines.
    Paint,
}

type P = (f32, f32);

/// A tapered, rounded bar; all numbers in picture pixels.
#[derive(Clone, Copy)]
struct Cap {
    a: P,
    b: P,
    ra: f32,
    rb: f32,
    c: Rgb,
    mat: Mat,
}

impl Cap {
    /// Distance inside the surface (positive inside) and the local radius.
    #[inline]
    fn inside(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let (px, py) = (x - self.a.0, y - self.a.1);
        let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(0.01)).clamp(0.0, 1.0);
        let r = self.ra + (self.rb - self.ra) * t;
        let (ex, ey) = (px - dx * t, py - dy * t);
        (r - (ex * ex + ey * ey).sqrt(), r)
    }
}

/// One body part: volumes that melt into each other, 3D height sculpts, and marks painted on them.
struct Part {
    volumes: Vec<Cap>,
    /// `(capsule, strength)` added directly into `height[]` before computing surface normals.
    /// Positive raises muscle ridges/cloth crests; negative carves grooves/fold valleys.
    sculpts: Vec<(Cap, f32)>,
    marks: Vec<(Cap, f32)>,
    /// Darkens parts on the far side of the body.
    depth: f32,
    /// Box-blur radius in fine pixels for smoothing joins.
    blur_r: usize,
}

impl Part {
    fn new(depth: f32, blur_r: usize) -> Self {
        Self { volumes: Vec::new(), sculpts: Vec::new(), marks: Vec::new(), depth, blur_r }
    }

    fn add(&mut self, f: &Frame, a: P, b: P, ra: f32, rb: f32, c: Rgb, mat: Mat) {
        self.volumes.push(f.cap(a, b, ra, rb, c, mat));
    }

    fn sculpt(&mut self, f: &Frame, a: P, b: P, ra: f32, rb: f32, strength: f32) {
        self.sculpts.push((f.cap(a, b, ra, rb, [0, 0, 0], Mat::Skin), strength));
    }

    fn mark(&mut self, f: &Frame, a: P, b: P, ra: f32, rb: f32, c: Rgb, mat: Mat, alpha: f32) {
        self.marks.push((f.cap(a, b, ra, rb, c, mat), alpha));
    }
}

/// Reusable scratch buffers so `paint()` and `render()` perform zero heap allocations per frame.
struct PaintScratch {
    height: Vec<f32>,
    cover: Vec<f32>,
    owner: Vec<u16>,
    top: Vec<f32>,
    blur_line: Vec<f32>,
    mask_px: Vec<u8>,
}

impl PaintScratch {
    fn new() -> Self {
        Self {
            height: Vec::new(),
            cover: Vec::new(),
            owner: Vec::new(),
            top: Vec::new(),
            blur_line: Vec::new(),
            mask_px: Vec::new(),
        }
    }

    fn prep(&mut self, n: usize) {
        self.height.clear();
        self.height.resize(n, 0.0);
        self.cover.clear();
        self.cover.resize(n, 0.0);
        self.owner.clear();
        self.owner.resize(n, 0);
        self.top.clear();
        self.top.resize(n, 0.0);
    }
}

thread_local! {
    static SCRATCH: RefCell<PaintScratch> = RefCell::new(PaintScratch::new());
}

/// Turns pose coordinates (y up) into picture pixels (y down).
#[derive(Clone, Copy)]
struct Frame {
    origin: P,
    /// Pixels per pose unit.
    s: f32,
    dir: f32,
    pivot: P,
    sin: f32,
    cos: f32,
}

impl Frame {
    fn at(&self, q: P) -> P {
        let (x, y) = (q.0 - self.pivot.0, q.1 - self.pivot.1);
        let (x, y) = (x * self.cos - y * self.sin, x * self.sin + y * self.cos);
        (
            self.origin.0 + self.dir * (x + self.pivot.0) * self.s,
            self.origin.1 - (y + self.pivot.1) * self.s,
        )
    }

    fn cap(&self, a: P, b: P, ra: f32, rb: f32, c: Rgb, mat: Mat) -> Cap {
        Cap { a: self.at(a), b: self.at(b), ra: ra * self.s, rb: rb * self.s, c, mat }
    }
}

fn along(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn plus(a: P, x: f32, y: f32) -> P {
    (a.0 + x, a.1 + y)
}

/// Unit vector from `a` to `b`, and the one at right angles to it.
fn axes(a: P, b: P) -> (P, P) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = (dx * dx + dy * dy).sqrt().max(0.01);
    ((dx / d, dy / d), (dy / d, -dx / d))
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Shades one body part with 3D sculpted relief normals, warm subsurface skin terminator,
/// realistic material highlights, and delicate colored contour ink over `cv`.
fn paint(cv: &mut Canvas, part: &Part, mask: &mut Mask, sc: &mut PaintScratch, clip_y: i32) {
    if part.volumes.is_empty() {
        return;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for c in &part.volumes {
        let r = c.ra.max(c.rb);
        x0 = x0.min(c.a.0.min(c.b.0) - r);
        y0 = y0.min(c.a.1.min(c.b.1) - r);
        x1 = x1.max(c.a.0.max(c.b.0) + r);
        y1 = y1.max(c.a.1.max(c.b.1) + r);
    }
    let (x0, y0) = (x0 as i32 - 2, y0 as i32 - 2);
    let (w, h) = ((x1 as i32 + 3 - x0).max(1) as usize, (y1 as i32 + 3 - y0).max(1) as usize);
    sc.prep(w * h);
    let height = &mut sc.height;
    let cover = &mut sc.cover;
    let owner = &mut sc.owner;
    let top = &mut sc.top;

    for (i, c) in part.volumes.iter().enumerate() {
        let r = c.ra.max(c.rb) + 1.0;
        let bx0 = ((c.a.0.min(c.b.0) - r) as i32 - x0).max(0) as usize;
        let by0 = ((c.a.1.min(c.b.1) - r) as i32 - y0).max(0) as usize;
        let bx1 = (((c.a.0.max(c.b.0) + r) as i32 - x0 + 1).max(0) as usize).min(w);
        let by1 = (((c.a.1.max(c.b.1) + r) as i32 - y0 + 1).max(0) as usize).min(h);
        for y in by0..by1 {
            for x in bx0..bx1 {
                let (d, rad) = c.inside((x as i32 + x0) as f32 + 0.5, (y as i32 + y0) as f32 + 0.5);
                if d <= -0.5 {
                    continue;
                }
                let k = y * w + x;
                cover[k] = cover[k].max((d + 0.5).min(1.0));
                let d = d.max(0.0).min(rad);
                let z = (d * (2.0 * rad - d)).max(0.0).sqrt();
                if z >= top[k] {
                    top[k] = z;
                    owner[k] = i as u16;
                }
                // Fourth-power blend: larger wins, near-equals fuse smoothly like sculpted anatomy.
                let z2 = z * z;
                height[k] += z2 * z2;
            }
        }
    }

    for v in height.iter_mut() {
        *v = v.sqrt().sqrt();
    }
    if part.blur_r > 0 {
        smooth(height, w, h, part.blur_r, &mut sc.blur_line);
    }

    // Apply 3D sculpted muscle ridges & cloth fold reliefs directly into height[] before normals!
    for &(c, strength) in &part.sculpts {
        let r = c.ra.max(c.rb) + 1.0;
        let bx0 = ((c.a.0.min(c.b.0) - r) as i32 - x0).max(0) as usize;
        let by0 = ((c.a.1.min(c.b.1) - r) as i32 - y0).max(0) as usize;
        let bx1 = (((c.a.0.max(c.b.0) + r) as i32 - x0 + 1).max(0) as usize).min(w);
        let by1 = (((c.a.1.max(c.b.1) + r) as i32 - y0 + 1).max(0) as usize).min(h);
        for y in by0..by1 {
            for x in bx0..bx1 {
                let k = y * w + x;
                if cover[k] <= 0.1 {
                    continue;
                }
                let (d, rad) = c.inside((x as i32 + x0) as f32 + 0.5, (y as i32 + y0) as f32 + 0.5);
                if d > 0.0 {
                    let t = (d / rad.max(0.1)).min(1.0);
                    let dome = t * t * (3.0 - 2.0 * t);
                    height[k] = (height[k] + strength * (SCALE as f32) * dome).max(0.0);
                }
            }
        }
    }

    // Crisp cast shadow thrown slightly down and right onto parts behind.
    let drop = 2 * SCALE;
    for y in 0..h {
        for x in 0..w {
            if cover[y * w + x] > 0.5 {
                let (sx, sy) = (x as i32 + x0 + drop / 2, y as i32 + y0 + drop / 2);
                if sy < clip_y && mask.take_shadow(sx, sy) {
                    cv.blend(sx, sy, [18, 8, 22], 0.30);
                }
            }
        }
    }

    let z_at = |x: usize, y: usize| height[y * w + x];
    let inv_s = 1.0 / (SCALE as f32);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let k = y * w + x;
            let alpha = cover[k];
            let (px, py) = (x as i32 + x0, y as i32 + y0);
            if alpha <= 0.0 || py >= clip_y {
                continue;
            }
            let v = part.volumes[usize::from(owner[k])];
            let (mut base, mut mat) = (v.c, v.mat);
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            for (m, a) in &part.marks {
                let (d, _) = m.inside(fx, fy);
                if d > -0.5 {
                    let t = (*a * (d + 0.5).min(1.0)).clamp(0.0, 1.0);
                    base = mix(base, m.c, t);
                    if t > 0.5 {
                        mat = m.mat;
                    }
                }
            }

            let nx = (z_at(x - 1, y) - z_at(x + 1, y)) * 0.80;
            let ny = (z_at(x, y - 1) - z_at(x, y + 1)) * 0.80;
            let len = (nx * nx + ny * ny + 1.0).sqrt();
            let (nx, ny, nz) = (nx / len, ny / len, 1.0 / len);

            // Key light from upper-left with richer realistic contrast.
            let raw_ndotl = nx * -0.52 + ny * -0.56 + nz * 0.64;
            let wrap = (raw_ndotl * 0.58 + 0.42).clamp(0.0, 1.0);
            let band = 0.30 * smoothstep(0.14, 0.36, wrap)
                + 0.42 * smoothstep(0.42, 0.66, wrap)
                + 0.28 * smoothstep(0.74, 0.90, wrap);

            let shine = (nx * -0.30 + ny * -0.36 + nz * 0.88).max(0.0);
            let (gloss, power) = match mat {
                Mat::Skin => (0.12, 18),
                Mat::Leather => (0.48, 22),
                Mat::Hair => (0.30, 10),
                Mat::Metal => (0.84, 18),
                Mat::Cloth => (0.02, 4),
                Mat::Paint => (0.0, 1),
            };
            let u = fx * inv_s;
            let t = fy * inv_s;
            let grain = match mat {
                Mat::Cloth => 0.94 + noise(u * 0.6, t * 0.38) * 0.12,
                Mat::Hair => 0.78 + noise(u * 2.8, t * 0.48) * 0.42,
                Mat::Skin => 0.97 + noise(u * 0.9, t * 0.9) * 0.06,
                _ => 1.0,
            };

            let lit = if mat == Mat::Paint {
                0.92 + band * 0.14
            } else if mat == Mat::Metal {
                0.34 + band * 0.96
            } else {
                0.38 + band * 0.78
            };

            let (cool, warm) = match mat {
                Mat::Skin => ([0.93, 0.72, 0.66], [1.06, 1.01, 0.94]),
                Mat::Metal => ([0.72, 0.78, 1.06], [1.05, 1.06, 1.12]),
                _ => ([0.78, 0.82, 1.06], [1.06, 1.01, 0.94]),
            };

            let spec_raw = shine.powi(power);
            let spec = if mat == Mat::Metal {
                smoothstep(0.28, 0.46, spec_raw) * gloss * 255.0
            } else if mat == Mat::Hair {
                spec_raw * gloss * 220.0
            } else {
                spec_raw * gloss * 255.0
            };

            // Warm rosy subsurface scattering right along the skin terminator!
            let sss = if mat == Mat::Skin {
                (-(raw_ndotl / 0.34).powi(2)).exp() * 0.15
            } else {
                0.0
            };
            let sss_rgb = [232.0, 92.0, 70.0];

            // Backlit silhouette rim light on trailing edges.
            let rim = if nx > 0.34 { (nx - 0.34) * (1.0 - nz * 0.82) * 2.2 } else { 0.0 };
            let rim_rgb = if mat == Mat::Skin {
                [172.0, 128.0, 118.0]
            } else if mat == Mat::Metal {
                [148.0, 198.0, 255.0]
            } else {
                [98.0, 136.0, 208.0]
            };

            let mut c = [0_u8; 3];
            for i in 0..3 {
                let tint = cool[i] + (warm[i] - cool[i]) * band;
                let v = f32::from(base[i]) * lit * tint * grain * part.depth
                    + sss * sss_rgb[i]
                    + spec
                    + rim * rim_rgb[i];
                c[i] = v.clamp(0.0, 255.0) as u8;
            }

            // Delicate subtle colored contour edge (no thick cartoon outline).
            let edge = cover[k - 1].min(cover[k + 1]).min(cover[k - w]).min(cover[k + w]);
            if edge < 0.36 {
                c = mix(c, shade(base, 0.28), 0.42);
            }
            cv.blend(px, py, c, alpha);
            if alpha > 0.5 {
                mask.cover(px, py);
            }
        }
    }
}

/// Two passes of a box blur to melt creases where muscle volumes meet.
fn smooth(v: &mut [f32], w: usize, h: usize, r: usize, line: &mut Vec<f32>) {
    for _ in 0..2 {
        for (start, step, len, count) in [(w, 1, w, h), (1, w, h, w)] {
            for n in 0..count {
                line.clear();
                line.extend((0..len).map(|i| v[n * start + i * step]));
                let mut sum: f32 = line.iter().take(r).sum();
                for i in 0..len {
                    if i + r < len {
                        sum += line[i + r];
                    }
                    if i > r {
                        sum -= line[i - r - 1];
                    }
                    v[n * start + i * step] = sum / (2 * r + 1) as f32;
                }
            }
        }
    }
}

/// Pixels of the current figure: 1 = covered, 2 = already shadowed.
struct Mask<'a> {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    px: &'a mut [u8],
}

impl<'a> Mask<'a> {
    fn cover(&mut self, x: i32, y: i32) {
        let (x, y) = (x - self.x0, y - self.y0);
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = 1;
        }
    }

    fn take_shadow(&mut self, x: i32, y: i32) -> bool {
        let (x, y) = (x - self.x0, y - self.y0);
        if x >= 0 && y >= 0 && x < self.w && y < self.h && self.px[(y * self.w + x) as usize] == 1 {
            self.px[(y * self.w + x) as usize] = 2;
            return true;
        }
        false
    }
}

/// Middle joint of a two-bone limb from `a` to `b`, bent toward `bend`.
fn joint(a: P, b: P, l1: f32, l2: f32, bend: f32) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = (dx * dx + dy * dy).sqrt().max(0.01);
    let along_len = if d >= l1 + l2 {
        d * l1 / (l1 + l2)
    } else {
        (l1 * l1 - l2 * l2 + d * d) / (2.0 * d)
    };
    let off = if d >= l1 + l2 {
        0.0
    } else {
        (l1 * l1 - along_len * along_len).max(0.0).sqrt()
    };
    (a.0 + dx / d * along_len - dy / d * off * bend, a.1 + dy / d * along_len + dx / d * off * bend)
}

fn arm(f: &Frame, look: &Look, s: P, h: P, depth: f32) -> Part {
    let mut p = Part::new(depth, (SCALE - 1).max(1) as usize);
    let b = look.bulk;
    let e = joint(s, h, 17.0, 17.0, -1.0);
    let (upper, mat) = if look.sleeves { (look.top, Mat::Cloth) } else { (look.skin, Mat::Skin) };
    let (_, n) = axes(s, e);
    let (d, side) = axes(e, h);

    // Sculpted deltoid cap, biceps peak, triceps horseshoe.
    p.add(f, plus(s, 0.0, -0.3), along(s, e, 0.24), 5.6 * b, 4.5 * b, upper, mat);
    p.add(f, along(s, e, 0.18), along(s, e, 0.90), 4.3 * b, 2.9 * b, upper, mat);
    p.add(f, plus(along(s, e, 0.42), n.0 * 1.1, n.1 * 1.1), plus(along(s, e, 0.66), n.0 * 0.8, n.1 * 0.8), 4.2 * b, 3.2 * b, upper, mat);
    // Real 3D height sculpting: deltoid separation groove, bicep peak, tricep ridge.
    p.sculpt(f, plus(along(s, e, 0.22), n.0 * 2.2 * b, n.1 * 2.2 * b), plus(along(s, e, 0.26), -n.0 * 2.2 * b, -n.1 * 2.2 * b), 1.4, 1.4, -0.55);
    p.sculpt(f, plus(along(s, e, 0.40), n.0 * 1.5 * b, n.1 * 1.5 * b), plus(along(s, e, 0.66), n.0 * 1.1 * b, n.1 * 1.1 * b), 2.1 * b, 1.6 * b, 0.85);
    p.sculpt(f, plus(along(s, e, 0.36), -n.0 * 1.6 * b, -n.1 * 1.6 * b), plus(along(s, e, 0.68), -n.0 * 1.2 * b, -n.1 * 1.2 * b), 1.7 * b, 1.3 * b, 0.65);

    // Outfit-specific arm hardware & wraps.
    match look.outfit {
        Outfit::Ninja => {
            p.add(f, plus(s, -1.5, 2.5), plus(s, 3.5, 2.0), 3.4 * b, 2.8 * b, [182, 192, 214], Mat::Metal);
            p.add(f, along(e, h, 0.22), along(e, h, 0.82), 4.1 * b, 2.8 * b, [172, 182, 206], Mat::Metal);
        }
        Outfit::Tactical => {
            if look.name == "BRUTUS" {
                p.add(f, plus(s, -1.2, 2.8), plus(s, 3.2, 2.6), 3.6 * b, 2.6 * b, [186, 194, 214], Mat::Metal);
                p.mark(f, plus(s, 1.0, 5.8), plus(s, 1.0, 7.6), 1.3, 0.4, [215, 224, 240], Mat::Metal, 0.95);
            }
            p.add(f, along(e, h, 0.56), along(e, h, 0.92), 3.3 * b, 2.9 * b, [42, 42, 48], Mat::Leather);
        }
        Outfit::MuayThai => {
            // Pra jiad sacred bicep armband with ribbon knot.
            let ab = along(s, e, 0.46);
            p.add(f, plus(ab, n.0 * 3.8 * b, n.1 * 3.8 * b), plus(ab, -n.0 * 3.8 * b, -n.1 * 3.8 * b), 1.3, 1.3, look.trim, Mat::Cloth);
            p.add(f, plus(ab, -n.0 * 3.8 * b, -n.1 * 3.8 * b), plus(ab, -n.0 * 6.5 * b - 2.0, -n.1 * 6.5 * b - 4.0), 0.9, 0.4, look.trim, Mat::Cloth);
        }
        _ => {}
    }

    // Forearm tapering crisply from elbow muscle to wrist with sculpted extensor ridge.
    p.add(f, e, along(e, h, 0.30), 3.1 * b, 4.2 * b, upper, mat);
    p.add(f, along(e, h, 0.30), along(e, h, 0.90), 4.1 * b, 2.2 * b, upper, mat);
    p.sculpt(f, plus(along(e, h, 0.14), side.0 * 1.2 * b, side.1 * 1.2 * b), plus(along(e, h, 0.56), side.0 * 0.8 * b, side.1 * 0.8 * b), 1.6 * b, 1.0 * b, 0.65);

    // Distinct gloves / hand wraps.
    let fist = b.min(1.18);
    match look.outfit {
        Outfit::Boxer => {
            // Thick padded championship boxing gloves with white cuff.
            p.add(f, along(e, h, 0.68), along(e, h, 0.92), 3.2 * fist, 3.6 * fist, [238, 238, 244], Mat::Leather);
            p.add(f, plus(h, d.0 * 0.4, d.1 * 0.4), plus(h, d.0 * 3.8, d.1 * 3.8), 5.0 * fist, 4.6 * fist, look.trim, Mat::Leather);
            p.add(f, plus(h, side.0 * 3.2, side.1 * 3.2), plus(h, side.0 * 3.0 + d.0 * 2.8, side.1 * 3.0 + d.1 * 2.8), 2.2 * fist, 1.8 * fist, look.trim, Mat::Leather);
        }
        Outfit::MuayThai => {
            // Authentic white cloth hand & forearm tape wraps.
            p.add(f, along(e, h, 0.56), along(e, h, 0.98), 3.0 * b, 2.7 * b, [238, 234, 224], Mat::Cloth);
            for t in [0.64, 0.76, 0.88] {
                let q = along(e, h, t);
                p.mark(f, plus(q, side.0 * 3.0 * b, side.1 * 3.0 * b), plus(q, -side.0 * 3.0 * b, -side.1 * 3.0 * b), 0.45, 0.45, [156, 146, 132], Mat::Cloth, 0.75);
            }
            p.add(f, plus(h, d.0 * 0.6, d.1 * 0.6), plus(h, d.0 * 2.8, d.1 * 2.8), 3.5 * fist, 3.1 * fist, [238, 234, 224], Mat::Cloth);
        }
        Outfit::Brawler | Outfit::Tactical => {
            // Fingerless knuckle-wrap combat gloves.
            p.add(f, along(e, h, 0.80), along(e, h, 0.98), 2.7 * b, 2.8 * b, look.trim, Mat::Leather);
            p.add(f, plus(h, d.0 * 0.5, d.1 * 0.5), plus(h, d.0 * 2.7, d.1 * 2.7), 3.5 * fist, 3.2 * fist, look.trim, Mat::Leather);
            p.mark(f, plus(h, d.0 * 2.6, d.1 * 2.6), plus(h, d.0 * 4.0, d.1 * 4.0), 1.4 * fist, 1.1 * fist, look.skin, Mat::Skin, 0.92);
            p.mark(f, plus(h, d.0 * 1.4, d.1 * 1.4), plus(h, d.0 * 1.8 + side.0 * 2.2, d.1 * 1.8 + side.1 * 2.2), 0.55, 0.55, [206, 214, 228], Mat::Metal, 0.85);
        }
        _ => {
            // Classic martial-arts wrist wrap + leather/cloth fist.
            p.add(f, along(e, h, 0.76), along(e, h, 0.96), 2.8 * b, 2.7 * b, look.trim, Mat::Cloth);
            p.add(f, plus(h, d.0 * 0.5, d.1 * 0.5), plus(h, d.0 * 2.8, d.1 * 2.8), 3.5 * fist, 3.2 * fist, look.trim, Mat::Leather);
            p.add(f, plus(h, side.0 * 2.4, side.1 * 2.4), plus(h, side.0 * 2.5 + d.0 * 2.2, side.1 * 2.5 + d.1 * 2.2), 1.6 * fist, 1.3 * fist, look.trim, Mat::Leather);
        }
    }
    if look.outfit != Outfit::Boxer {
        for k in [-1.3, 0.5] {
            let q = plus(h, side.0 * k * fist, side.1 * k * fist);
            p.mark(f, plus(q, d.0 * 1.7, d.1 * 1.7), plus(q, d.0 * 4.8, d.1 * 4.8), 0.35, 0.35, shade(look.trim, 0.42), Mat::Leather, 0.75);
        }
    }
    if look.sleeves {
        p.mark(f, plus(e, n.0 * 2.8, n.1 * 2.8), plus(e, -n.0 * 2.0, -n.1 * 2.0), 0.75, 0.35, shade(look.top, 0.48), Mat::Cloth, 0.65);
        p.mark(f, plus(e, n.0 * 2.8, n.1 * 2.8 + 1.0), plus(e, -n.0 * 1.6, -n.1 * 1.6 + 0.9), 0.5, 0.25, shade(look.top, 1.18), Mat::Cloth, 0.30);
        let cuff = along(e, h, 0.78);
        p.mark(f, plus(cuff, side.0 * 3.4 * b, side.1 * 3.4 * b), plus(cuff, -side.0 * 3.4 * b, -side.1 * 3.4 * b), 0.9, 0.9, look.trim, Mat::Cloth, 0.9);
    }
    p
}

fn leg(f: &Frame, look: &Look, h: P, foot: P, depth: f32) -> Part {
    let mut p = Part::new(depth, (SCALE - 1).max(1) as usize);
    let b = look.bulk;
    let ankle = plus(foot, 0.0, 4.0);
    let knee = joint(h, ankle, 24.0, 23.0, 1.0);
    let (lower, mat) = if look.shorts { (look.skin, Mat::Skin) } else { (look.legs, Mat::Cloth) };
    let (_, n) = axes(h, knee);
    let (_, n2) = axes(knee, ankle);
    let baggy = matches!(look.outfit, Outfit::Gi | Outfit::Monk | Outfit::KungFu);

    // Athletic thigh with 3D sculpted quadriceps teardrop ridge.
    let th = if baggy { 1.08 } else { 0.94 };
    p.add(f, h, along(h, knee, 0.36), 5.8 * b * th, 5.4 * b * th, look.legs, Mat::Cloth);
    p.add(f, along(h, knee, 0.30), along(h, knee, 0.92), 5.4 * b * th, 3.8 * b, look.legs, Mat::Cloth);
    if !baggy {
        p.sculpt(f, plus(along(h, knee, 0.22), n.0 * 2.0 * b, n.1 * 2.0 * b), plus(along(h, knee, 0.78), n.0 * 1.6 * b, n.1 * 1.6 * b), 2.3 * b, 1.8 * b, 0.80);
    }

    if look.shorts {
        // Wide satin Muay Thai fight shorts with contrasting hem & gold side stripe.
        p.add(f, along(h, knee, 0.06), along(h, knee, 0.56), 6.2 * b, 5.7 * b, look.legs, Mat::Leather);
        p.mark(f, along(h, knee, 0.12), along(h, knee, 0.54), 1.3 * b, 1.2 * b, look.trim, Mat::Cloth, 0.92);
        let hem = along(h, knee, 0.55);
        p.mark(f, plus(hem, n.0 * 6.4 * b, n.1 * 6.4 * b), plus(hem, -n.0 * 6.4 * b, -n.1 * 6.4 * b), 1.0, 1.0, look.trim, Mat::Cloth, 0.95);
        p.add(f, along(h, knee, 0.54), knee, 4.1 * b, 3.4 * b, look.skin, Mat::Skin);
    }

    // Lower leg: always rendered (bare muscular calves for Muay Thai shorts, baggy or fitted pants otherwise).
    if baggy {
        // Dramatic baggy karate / monk / kung-fu pants flaring at the calf.
        p.add(f, knee, along(knee, ankle, 0.45), 4.1 * b, 5.8 * b, lower, mat);
        p.add(f, along(knee, ankle, 0.42), along(knee, ankle, 0.90), 5.6 * b, 3.2 * b, lower, mat);
        // Diagonal 3D pleated fold crests + valleys for dynamic cloth relief.
        for t in [0.22, 0.48, 0.72] {
            let q = along(knee, ankle, t);
            p.sculpt(f, plus(q, n2.0 * 4.4 * b, n2.1 * 4.4 * b + 1.0), plus(q, -n2.0 * 2.6 * b, -n2.1 * 2.6 * b - 0.8), 1.4, 0.9, 0.72);
            p.sculpt(f, plus(q, n2.0 * 4.6 * b, n2.1 * 4.6 * b), plus(q, -n2.0 * 3.0 * b, -n2.1 * 3.0 * b - 2.0), 1.1, 0.7, -0.58);
            p.mark(f, plus(q, n2.0 * 4.6 * b, n2.1 * 4.6 * b), plus(q, -n2.0 * 3.0 * b, -n2.1 * 3.0 * b - 2.0), 0.75, 0.3, shade(lower, 0.45), Mat::Cloth, 0.48);
        }
    } else {
        // Athletic fitted calf or bare muscular Muay Thai shin/calf with twin-headed gastrocnemius sculpt.
        p.add(f, knee, along(knee, ankle, 0.30), 3.6 * b, 4.5 * b, lower, mat);
        p.add(f, plus(along(knee, ankle, 0.22), n2.0 * 1.1, n2.1 * 1.1), along(knee, ankle, 0.55), 4.2 * b, 3.1 * b, lower, mat);
        p.add(f, along(knee, ankle, 0.50), ankle, 3.1 * b, 2.3 * b, lower, mat);
        p.sculpt(f, plus(along(knee, ankle, 0.16), -n2.0 * 1.5 * b, -n2.1 * 1.5 * b), plus(along(knee, ankle, 0.52), -n2.0 * 1.1 * b, -n2.1 * 1.1 * b), 1.8 * b, 1.3 * b, 0.82);
        if look.shorts {
            p.sculpt(f, plus(along(knee, ankle, 0.12), n2.0 * 1.2 * b, n2.1 * 1.2 * b), plus(along(knee, ankle, 0.68), n2.0 * 0.8 * b, n2.1 * 0.8 * b), 1.0, 0.7, 0.48);
        }
        // Knee pad for tactical fighters.
        if look.outfit == Outfit::Tactical {
            p.add(f, plus(knee, n.0 * 2.2 * b, n.1 * 2.2 * b), plus(knee, n.0 * 1.8 * b, n.1 * 1.8 * b), 2.8 * b, 2.6 * b, [42, 42, 50], Mat::Leather);
        }
    }

    // Shin wraps / high-top boots / tabi.
    let (shoe, shoe_mat) = if look.shorts { (look.skin, Mat::Skin) } else { (look.trim, Mat::Leather) };
    if look.outfit == Outfit::Ninja || look.outfit == Outfit::Monk {
        p.add(f, along(knee, ankle, 0.56), ankle, 3.2 * b, 2.6 * b, look.trim, Mat::Cloth);
        for t in [0.64, 0.76, 0.88] {
            let q = along(knee, ankle, t);
            p.mark(f, plus(q, n2.0 * 3.2 * b, n2.1 * 3.2 * b), plus(q, -n2.0 * 3.2 * b, -n2.1 * 3.2 * b), 0.4, 0.4, shade(look.trim, 0.45), Mat::Cloth, 0.75);
        }
    } else if matches!(look.outfit, Outfit::Brawler | Outfit::Tactical | Outfit::Boxer) {
        // Sturdy high-top laced combat / boxing boots.
        let bc = if look.outfit == Outfit::Boxer { look.trim } else { shade(look.trim, 0.82) };
        p.add(f, along(knee, ankle, 0.62), ankle, 3.3 * b, 2.9 * b, bc, Mat::Leather);
        p.mark(f, plus(along(knee, ankle, 0.62), n2.0 * 3.0 * b, n2.1 * 3.0 * b), plus(along(knee, ankle, 0.62), -n2.0 * 3.0 * b, -n2.1 * 3.0 * b), 0.8, 0.8, [224, 224, 232], Mat::Cloth, 0.6);
    } else if !look.shorts {
        let cuff = along(knee, ankle, 0.86);
        p.mark(f, plus(cuff, n2.0 * 4.0 * b, n2.1 * 4.0 * b), plus(cuff, -n2.0 * 2.5 * b, -n2.1 * 2.5 * b), 0.8, 0.4, shade(lower, 0.44), Mat::Cloth, 0.72);
    }

    // Sculpted foot / boot / wrapped Muay Thai ankle.
    p.add(f, plus(foot, -0.8, 2.8), ankle, 2.7 * b, 2.4 * b, shoe, shoe_mat);
    p.add(f, plus(foot, 0.0, 2.4), plus(foot, 5.8, 2.0), 2.6 * b, 2.2 * b, shoe, shoe_mat);
    p.add(f, plus(foot, 5.8, 1.8), plus(foot, 9.6, 1.4), 2.1 * b, 1.5 * b, shoe, shoe_mat);
    if look.shorts {
        p.add(f, along(knee, ankle, 0.78), ankle, 2.9 * b, 2.7 * b, look.trim, Mat::Cloth);
    } else {
        p.mark(f, plus(foot, -3.2, 0.5), plus(foot, 11.4, 0.3), 0.85, 0.85, shade(look.trim, 0.25), Mat::Leather, 0.95);
    }
    p
}

fn trunk(f: &Frame, look: &Look, hip: P, chest: P) -> Part {
    let mut p = Part::new(1.0, (SCALE - 1).max(1) as usize);
    let b = look.bulk;
    let (up, side) = axes(hip, chest);
    let off = |base: P, a: f32, s: f32| (base.0 + up.0 * a + side.0 * s, base.1 + up.1 * a + side.1 * s);
    let bare = look.outfit == Outfit::MuayThai;
    let (top, mat) = if bare { (look.skin, Mat::Skin) } else { (look.top, Mat::Cloth) };

    // Athletic V-taper torso: streamlined pelvis flowing up to broad sculpted chest & shoulders.
    p.add(f, off(hip, 1.2, 0.6), off(hip, 5.5, 0.4), 4.7 * b, 5.2 * b, look.legs, Mat::Cloth);
    p.add(f, off(hip, 6.0, 0.0), off(hip, 13.5, 0.4), 5.6 * b, 7.0 * b, top, mat);
    p.add(f, off(hip, 13.0, 0.0), off(chest, -1.5, 0.2), 7.0 * b, 10.2 * b, top, mat);
    // Broad 3/4 sculpted pectoral shelf & latissimus back flare.
    p.add(f, off(chest, -1.5, 4.9 * b), off(chest, 1.8, 2.3 * b), 6.4 * b, 5.7 * b, top, mat);
    p.add(f, off(chest, 0.0, -4.4 * b), off(chest, 3.8, -3.4 * b), 6.8 * b, 5.9 * b, top, mat);
    p.sculpt(f, off(chest, 0.5, 4.8 * b), off(chest, -2.5, 1.2 * b), 2.8 * b, 2.4 * b, 0.95);
    p.sculpt(f, off(chest, -2.0, -4.2 * b), off(hip, 9.0, -3.6 * b), 2.6 * b, 1.8 * b, 0.72);

    // Muscular trapezius & shorter, thicker heroic neck.
    p.add(f, off(chest, 4.6, -5.6 * b), off(chest, 9.6, -0.4), 3.9 * b, 3.1 * b, look.skin, Mat::Skin);
    p.add(f, off(chest, 4.8, 4.8 * b), off(chest, 9.4, 1.0), 3.1 * b, 2.7 * b, look.skin, Mat::Skin);
    p.add(f, off(chest, 5.4, 0.4), off(chest, 12.6, 1.0), 4.1 * b, 3.3 * b, look.skin, Mat::Skin);

    let line = |p: &mut Part, a: P, c: P, r: f32, col: Rgb, alpha: f32| {
        p.mark(f, a, c, r, r * 0.65, col, Mat::Cloth, alpha);
    };
    let crease = shade(top, 0.48);

    match look.outfit {
        Outfit::Gi => {
            // Bold V-neck open gi lapels with real 3D raised thickness + clean flat-draped tunic skirt.
            line(&mut p, off(chest, 8.8, -1.0), off(chest, -2.5, 6.4), 2.1, look.skin, 0.96);
            p.sculpt(f, off(chest, 9.2, -2.2), off(chest, -4.2, 5.8), 1.6, 1.3, 0.78);
            p.sculpt(f, off(chest, 8.6, 0.2), off(chest, -3.5, 6.8), 1.2, 1.0, -0.52);
            line(&mut p, off(chest, 9.2, -2.2), off(chest, -4.2, 5.8), 1.3, shade(look.top, 1.18), 0.95);
            line(&mut p, off(chest, 8.6, 0.2), off(chest, -3.5, 6.8), 1.0, crease, 0.8);
            line(&mut p, off(chest, -4.0, 6.2), off(hip, 8.0, 2.4), 0.8, crease, 0.75);
            line(&mut p, off(chest, -6.0, -7.2 * b), off(hip, 10.0, -1.0), 0.75, crease, 0.55);
            // Cleanly draped gi tunic skirt with subtle vertical fold shadows.
            p.add(f, off(hip, 5.0, 0.6), off(hip, -4.4, 0.9), 4.9 * b, 5.1 * b, look.top, Mat::Cloth);
            for s in [-2.0 * b, 0.8 * b, 3.0 * b] {
                line(&mut p, off(hip, 4.2, s), off(hip, -5.8, s + 0.5), 0.55, crease, 0.58);
            }
            line(&mut p, off(hip, -5.6, -4.4 * b), off(hip, -5.6, 5.2 * b), 0.65, shade(look.top, 0.62), 0.72);
        }
        Outfit::Monk => {
            // Draped Shaolin robe wrap (prayer beads are drawn in the foreground accessories layer).
            line(&mut p, off(chest, 8.6, -2.0), off(chest, -5.0, 6.8), 2.2, look.skin, 0.95);
            line(&mut p, off(chest, 7.6, -4.0), off(hip, 9.0, 6.0), 2.0, shade(look.top, 0.76), 0.9);
            p.add(f, off(hip, 4.4, 0.6), off(hip, -7.2, 0.8), 5.1 * b, 4.9 * b, look.top, Mat::Cloth);
        }
        Outfit::Ninja => {
            // Crossed chest harness straps + metallic plate.
            line(&mut p, off(chest, 7.2, -4.8 * b), off(hip, 9.5, 5.2 * b), 1.2, [28, 24, 42], 0.95);
            line(&mut p, off(chest, 7.2, 5.2 * b), off(hip, 9.5, -4.8 * b), 1.2, [28, 24, 42], 0.95);
            p.mark(f, off(chest, 1.0, 2.2 * b), off(chest, -2.5, 3.8 * b), 2.2, 1.6, [182, 194, 218], Mat::Metal, 0.92);
            // Tapered shinobi tabard flap.
            p.add(f, off(hip, 4.5, 1.4), off(hip, -6.8, 2.0), 4.2 * b, 3.0 * b, look.top, Mat::Cloth);
        }
        Outfit::Brawler => {
            // Popped street jacket collar around the back of the neck.
            p.add(f, off(chest, 7.2, -3.4 * b), off(chest, 11.4, -1.6 * b), 2.8 * b, 1.8 * b, look.top, Mat::Cloth);
            // Open street jacket revealing crisp shirt/tee (plus crimson tie for Reeve).
            let inner = if look.name == "REEVE" { [238, 238, 244] } else { [32, 34, 42] };
            line(&mut p, off(chest, 8.8, 1.0), off(hip, 8.5, 4.5), 3.6, inner, 0.96);
            if look.name == "REEVE" {
                line(&mut p, off(chest, 8.2, 2.8), off(hip, 11.0, 5.0), 1.15, [202, 34, 46], 0.98);
            }
            // Jacket lapels.
            line(&mut p, off(chest, 9.2, -2.4), off(chest, -2.0, 2.0), 1.6, shade(look.top, 1.16), 0.95);
            line(&mut p, off(chest, 8.8, 4.2), off(chest, -2.0, 6.8), 1.4, shade(look.top, 0.65), 0.9);
            line(&mut p, off(chest, -6.0, -7.0 * b), off(hip, 10.0, -1.0), 0.7, crease, 0.55);
        }
        Outfit::Tactical => {
            // Heavy sleeveless tactical vest with shoulder straps (dog tags in foreground accessories layer).
            line(&mut p, off(chest, 8.8, -1.2), off(chest, 1.5, 5.5), 1.9, look.skin, 0.95);
            line(&mut p, off(chest, 8.0, 3.6), off(hip, 10.5, 4.2), 1.4, [42, 46, 54], 0.9);
            line(&mut p, off(chest, -2.0, -6.8 * b), off(chest, -2.0, 6.8 * b), 1.1, [42, 46, 54], 0.85);
        }
        Outfit::Boxer => {
            // Athletic white tank top with bold crimson racing stripes.
            line(&mut p, off(chest, 9.0, -1.2), off(chest, 1.2, 6.0), 2.1, look.skin, 0.96);
            line(&mut p, off(chest, 7.2, 0.4), off(hip, 8.5, 1.0), 1.5, look.trim, 0.95);
            line(&mut p, off(chest, 7.2, -2.6), off(hip, 8.5, -2.0), 1.0, look.trim, 0.92);
        }
        Outfit::KungFu => {
            // High Mandarin collar, gold frog clasps & silk flaring skirt.
            p.add(f, off(chest, 6.5, 0.5), off(chest, 11.2, 1.2), 4.4 * b, 3.7 * b, look.top, Mat::Cloth);
            line(&mut p, off(chest, 10.6, -2.0), off(chest, 10.6, 4.5), 0.75, look.trim, 0.95);
            line(&mut p, off(chest, 9.2, 4.2), off(hip, 8.0, 4.8), 0.65, shade(look.top, 0.42), 0.85);
            for a in [5.5, 1.2, -3.2, -7.6] {
                let cp = off(chest, a, 4.4);
                p.mark(f, plus(cp, -1.6, 0.0), plus(cp, 1.6, 0.0), 0.65, 0.65, look.trim, Mat::Metal, 0.96);
            }
            p.add(f, off(hip, 4.6, 0.6), off(hip, -6.4, 0.8), 5.0 * b, 4.7 * b, look.top, Mat::Cloth);
        }
        Outfit::MuayThai => {
            // Defined muscular bare torso: 3D sculpted pecs, sternum groove, 6-pack abs!
            p.add(f, off(chest, -2.5, 4.2 * b), off(chest, 0.5, 2.0 * b), 5.6 * b, 5.2 * b, top, mat);
            p.sculpt(f, off(chest, -4.8, 7.6 * b), off(chest, -4.2, -0.8), 1.2, 1.0, -0.62);
            p.sculpt(f, off(chest, 2.6, 2.2), off(chest, -4.4, 2.0), 1.0, 0.9, -0.45);
            for a in [-8.4, -12.6, -16.8] {
                p.sculpt(f, off(chest, a + 1.4, 4.8 * b), off(chest, a + 1.2, 1.6), 1.8 * b, 1.4 * b, 0.65);
                p.sculpt(f, off(chest, a, 5.4 * b), off(chest, a - 0.3, 1.4), 0.9, 0.8, -0.42);
            }
            let anat = mix(shade(look.skin, 0.66), [122, 46, 36], 0.24);
            line(&mut p, off(chest, -4.8, 8.2 * b), off(chest, -4.2, -1.2), 0.50, anat, 0.24);
            line(&mut p, off(chest, 3.0, 2.5), off(chest, -4.4, 2.0), 0.42, anat, 0.18);
            if look.scar {
                // Subtle weathered warrior battle scar across chest.
                line(&mut p, off(chest, 3.8, -2.5 * b), off(chest, -7.5, 5.6 * b), 0.55, mix(look.skin, [212, 136, 122], 0.45), 0.45);
            }
        }
        Outfit::Casual => {
            line(&mut p, off(chest, 8.8, -1.0), off(chest, 1.5, 5.8), 1.8, look.skin, 0.94);
            line(&mut p, off(chest, -6.0, -6.5 * b), off(hip, 10.0, -1.0), 0.65, crease, 0.45);
        }
    }

    // Belt / Championship Sash / Knot & tails.
    match look.outfit {
        Outfit::Boxer | Outfit::Tactical | Outfit::Brawler => {
            let belt_c = if look.outfit == Outfit::Boxer { [42, 34, 28] } else { [38, 34, 34] };
            let buckle_c = if look.outfit == Outfit::Boxer { [248, 206, 66] } else { [204, 212, 228] };
            p.add(f, off(hip, 6.2, -5.8 * b), off(hip, 6.6, 5.8 * b), 2.1, 2.1, belt_c, Mat::Leather);
            p.mark(f, off(hip, 6.2, 4.4 * b), off(hip, 6.2, 6.8 * b), 2.3, 2.1, buckle_c, Mat::Metal, 0.98);
        }
        Outfit::MuayThai => {
            // Wide ornate Muay Thai satin waistband.
            p.add(f, off(hip, 6.8, -5.8 * b), off(hip, 7.0, 5.8 * b), 2.9, 2.9, look.trim, Mat::Cloth);
            p.mark(f, off(hip, 6.8, 3.8 * b), off(hip, 6.8, 6.4 * b), 2.0, 2.0, shade(look.legs, 1.2), Mat::Leather, 0.9);
        }
        Outfit::Casual => {
            p.add(f, off(hip, 6.0, -5.6 * b), off(hip, 6.2, 5.6 * b), 1.6, 1.6, [44, 38, 36], Mat::Leather);
        }
        _ => {
            // Tied martial-arts obi belt with knot and hanging cloth tails.
            p.add(f, off(hip, 6.2, -5.8 * b), off(hip, 6.6, 6.0 * b), 2.3, 2.3, look.trim, Mat::Cloth);
            p.add(f, off(hip, 6.2, 6.2 * b), off(hip, 5.8, 6.8 * b), 2.6, 2.4, look.trim, Mat::Cloth);
            let knot = off(hip, 5.4, 6.6 * b);
            p.add(f, knot, plus(knot, 2.4, -10.5), 1.45, 0.85, look.trim, Mat::Cloth);
            p.add(f, knot, plus(knot, -1.8, -9.2), 1.35, 0.78, look.trim, Mat::Cloth);
        }
    }
    p
}

/// Sculpted heroic side-profile head facing +x, centred on `c`. `r` is ~half its height.
fn head(f: &Frame, look: &Look, c: P, r: f32) -> Part {
    let mut p = Part::new(1.0, 1);
    let q = |x: f32, y: f32| (c.0 + x * r, c.1 + y * r);
    let (skin, hair) = (look.skin, look.hair);
    let dark = shade(skin, 0.56);
    let mask = look.style == Hair::Hood;

    // Heroic skull, strong brow, sharp jawline & chiseled chin.
    p.add(f, q(-0.18, 0.24), q(0.08, 0.26), 0.76 * r, 0.74 * r, skin, Mat::Skin);
    p.add(f, q(0.18, 0.14), q(0.26, -0.30), 0.54 * r, 0.42 * r, skin, Mat::Skin);
    // Angular jaw sweep into a firm sculpted chin.
    p.add(f, q(-0.22, -0.24), q(0.48, -0.60), 0.32 * r, 0.24 * r, skin, Mat::Skin);
    p.add(f, q(0.46, -0.60), q(0.60, -0.56), 0.20 * r, 0.14 * r, skin, Mat::Skin);
    // Crisp straight nose bridge (no bulbous ball).
    p.add(f, q(0.66, 0.15), q(0.80, -0.13), 0.08 * r, 0.095 * r, skin, Mat::Skin);
    p.mark(f, q(0.68, -0.19), q(0.79, -0.18), 0.045 * r, 0.04 * r, dark, Mat::Skin, 0.72);
    // Sculpted brow ridge.
    p.add(f, q(0.28, 0.30), q(0.72, 0.24), 0.14 * r, 0.11 * r, skin, Mat::Skin);

    // Realistic compact deep-set shadowed eye under overhanging sculpted brow ridge.
    p.sculpt(f, q(0.28, 0.26), q(0.76, 0.20), 0.16 * r, 0.13 * r, 0.72);
    p.sculpt(f, q(0.38, 0.06), q(0.72, 0.055), 0.12 * r, 0.10 * r, -0.52);
    p.sculpt(f, q(0.42, -0.14), q(0.12, -0.32), 0.14 * r, 0.10 * r, 0.45);
    p.mark(f, q(0.42, 0.145), q(0.72, 0.135), 0.045 * r, 0.036 * r, dark, Mat::Skin, 0.62);
    // Compact natural off-white sclera.
    p.mark(f, q(0.46, 0.065), q(0.68, 0.062), 0.052 * r, 0.046 * r, [224, 218, 212], Mat::Paint, 0.96);
    // Colored fighter iris + pupil + tiny crisp catchlight.
    p.mark(f, q(0.58, 0.062), q(0.64, 0.062), 0.048 * r, 0.048 * r, look.eye, Mat::Paint, 1.0);
    p.mark(f, q(0.60, 0.062), q(0.64, 0.062), 0.028 * r, 0.028 * r, [18, 14, 18], Mat::Paint, 1.0);
    p.mark(f, q(0.57, 0.086), q(0.58, 0.086), 0.018 * r, 0.018 * r, [255, 255, 255], Mat::Paint, 0.96);
    // Sharp upper eyelid lash crevice.
    p.mark(f, q(0.42, 0.118), q(0.72, 0.108), 0.030 * r, 0.024 * r, [22, 14, 16], Mat::Paint, 0.94);

    // Fierce tapered slanted eyebrow (slants down toward nose for intensity).
    let brow = if look.style == Hair::Bald { shade(skin, 0.36) } else { shade(hair, 0.55) };
    p.mark(f, q(0.28, 0.32), q(0.75, 0.23), 0.082 * r, 0.046 * r, brow, Mat::Paint, 0.96);

    // Determined clenched mouth line + subtle lower-lip shadow.
    p.mark(f, q(0.50, -0.39), q(0.76, -0.37), 0.036 * r, 0.03 * r, [76, 32, 32], Mat::Paint, 0.92);
    p.mark(f, q(0.55, -0.47), q(0.70, -0.46), 0.045 * r, 0.035 * r, dark, Mat::Skin, 0.48);
    // Subtle cheekbone plane line.
    p.mark(f, q(0.46, -0.14), q(0.10, -0.34), 0.055 * r, 0.03 * r, dark, Mat::Skin, 0.24);

    if look.scar {
        // Subtle weathered scar cutting across the eye & cheek.
        p.mark(f, q(0.46, 0.28), q(0.54, -0.32), 0.036 * r, 0.03 * r, mix(skin, [212, 136, 122], 0.45), Mat::Skin, 0.48);
    }

    if !mask && look.style != Hair::Long {
        // Clean ear at jaw hinge.
        p.add(f, q(-0.30, 0.04), q(-0.28, -0.22), 0.17 * r, 0.13 * r, mix(skin, [212, 112, 96], 0.22), Mat::Skin);
        p.mark(f, q(-0.29, 0.0), q(-0.27, -0.14), 0.065 * r, 0.05 * r, dark, Mat::Skin, 0.68);
    }

    if look.beard {
        if look.style == Hair::Long {
            // Iconic wise martial master fuller layered white beard & mustache.
            p.add(f, q(0.38, -0.28), q(0.76, -0.40), 0.11 * r, 0.06 * r, hair, Mat::Hair);
            p.add(f, q(0.30, -0.34), q(0.56, -0.68), 0.18 * r, 0.10 * r, shade(hair, 0.92), Mat::Hair);
            p.add(f, q(-0.18, -0.36), q(0.48, -0.74), 0.28 * r, 0.24 * r, hair, Mat::Hair);
            p.add(f, q(0.18, -0.60), q(0.54, -1.24), 0.34 * r, 0.18 * r, hair, Mat::Hair);
            p.add(f, q(0.36, -0.96), q(0.62, -1.48), 0.22 * r, 0.06 * r, shade(hair, 0.94), Mat::Hair);
        } else {
            // Rugged sculpted jawline beard & mustache.
            p.add(f, q(-0.02, -0.50), q(0.52, -0.66), 0.30 * r, 0.24 * r, hair, Mat::Hair);
            p.add(f, q(-0.28, -0.18), q(0.06, -0.54), 0.15 * r, 0.24 * r, hair, Mat::Hair);
            p.add(f, q(0.42, -0.30), q(0.76, -0.32), 0.085 * r, 0.07 * r, hair, Mat::Hair);
        }
    }

    let tuft = |p: &mut Part, a: (f32, f32), b: (f32, f32), ra: f32, rb: f32, col: Rgb, mat: Mat| {
        p.add(f, q(a.0, a.1), q(b.0, b.1), ra * r, rb * r, col, mat);
    };
    let cap = |p: &mut Part, col: Rgb, mat: Mat| {
        p.add(f, q(-0.28, 0.56), q(0.24, 0.68), 0.66 * r, 0.44 * r, col, mat);
        p.add(f, q(-0.56, 0.34), q(-0.52, -0.16), 0.42 * r, 0.24 * r, col, mat);
        // Clean temple sideburn framing the face.
        p.add(f, q(-0.10, 0.32), q(-0.12, -0.16), 0.17 * r, 0.08 * r, col, mat);
    };

    match look.style {
        Hair::Bald => {
            p.mark(f, q(-0.26, 0.72), q(0.08, 0.78), 0.18 * r, 0.12 * r, shade(skin, 1.32), Mat::Skin, 0.40);
        }
        Hair::Short => {
            cap(&mut p, hair, Mat::Hair);
            tuft(&mut p, (0.04, 0.80), (0.64, 0.64), 0.30, 0.14, hair, Mat::Hair);
            tuft(&mut p, (-0.18, 0.88), (0.28, 0.94), 0.24, 0.10, hair, Mat::Hair);
        }
        Hair::Ponytail => {
            cap(&mut p, hair, Mat::Hair);
            // Dynamic sweeping bangs over forehead + layered flying ponytail.
            tuft(&mut p, (0.24, 0.74), (0.76, 0.36), 0.22, 0.04, hair, Mat::Hair);
            tuft(&mut p, (-0.78, 0.46), (-1.42, 0.12), 0.30, 0.32, hair, Mat::Hair);
            tuft(&mut p, (-1.42, 0.12), (-1.88, -0.96), 0.32, 0.05, hair, Mat::Hair);
            tuft(&mut p, (-1.34, -0.02), (-1.62, -1.10), 0.20, 0.04, shade(hair, 0.82), Mat::Hair);
            tuft(&mut p, (-0.80, 0.48), (-0.94, 0.38), 0.19, 0.19, look.trim, Mat::Cloth);
        }
        Hair::Spiky => {
            cap(&mut p, hair, Mat::Hair);
            // Fuller crown mass behind spikes so they read as sculpted anime hair, not vertical pins.
            tuft(&mut p, (-0.54, 0.58), (0.28, 0.80), 0.56, 0.44, hair, Mat::Hair);
            tuft(&mut p, (-0.70, 0.36), (-0.42, 0.72), 0.40, 0.34, shade(hair, 0.92), Mat::Hair);
            for &(x, y, dx, dy, rad) in &[
                (-0.76_f32, 0.34_f32, -0.60_f32, 0.56_f32, 0.30_f32),
                (-0.66, 0.56, -0.58, 0.86, 0.34),
                (-0.42, 0.68, -0.46, 1.02, 0.36),
                (-0.14, 0.74, -0.34, 1.04, 0.36),
                (0.14, 0.72, -0.18, 0.92, 0.34),
                (0.38, 0.64, 0.14, 0.68, 0.30),
                (0.50, 0.50, 0.36, 0.36, 0.24),
            ] {
                tuft(&mut p, (x, y), (x + dx, y + dy), rad, 0.04, hair, Mat::Hair);
            }
        }
        Hair::Mohawk => {
            p.mark(f, q(-0.56, 0.42), q(0.24, 0.66), 0.38 * r, 0.28 * r, shade(skin, 0.65), Mat::Skin, 0.42);
            // Dark shaved base contour grounding the mohawk crest.
            tuft(&mut p, (-0.64, 0.52), (0.58, 0.54), 0.24, 0.20, shade(look.hair, 0.85), Mat::Hair);
            for &(x, y, dx, h_top, rad) in &[
                (-0.66_f32, 0.54_f32, -0.18_f32, 1.18_f32, 0.28_f32),
                (-0.42, 0.64, -0.12, 1.44, 0.32),
                (-0.16, 0.70, -0.06, 1.56, 0.34),
                (0.12, 0.70, -0.02, 1.54, 0.34),
                (0.36, 0.64, 0.06, 1.38, 0.30),
                (0.56, 0.56, 0.14, 1.14, 0.26),
            ] {
                tuft(&mut p, (x * 0.90, y), (x + dx, h_top), rad, 0.05, look.trim, Mat::Hair);
            }
        }
        Hair::Long => {
            cap(&mut p, hair, Mat::Hair);
            tuft(&mut p, (-0.56, 0.30), (-0.76, -0.92), 0.52, 0.38, hair, Mat::Hair);
            tuft(&mut p, (-0.76, -0.92), (-1.08, -1.96), 0.38, 0.08, hair, Mat::Hair);
            tuft(&mut p, (0.14, 0.66), (-0.06, -0.26), 0.22, 0.10, hair, Mat::Hair);
        }
        Hair::Cap => {
            tuft(&mut p, (-0.48, 0.18), (-0.46, -0.24), 0.36, 0.22, hair, Mat::Hair);
            tuft(&mut p, (-0.28, 0.62), (0.20, 0.72), 0.70, 0.56, look.trim, Mat::Cloth);
            tuft(&mut p, (0.48, 0.50), (1.44, 0.36), 0.17, 0.08, shade(look.trim, 0.75), Mat::Leather);
            p.mark(f, q(0.32, 0.66), q(0.54, 0.64), 0.16 * r, 0.14 * r, [222, 206, 118], Mat::Metal, 0.92);
            p.mark(f, q(-0.88, 0.42), q(0.68, 0.48), 0.06 * r, 0.06 * r, shade(look.trim, 0.40), Mat::Cloth, 0.85);
        }
        Hair::Bun => {
            cap(&mut p, hair, Mat::Hair);
            tuft(&mut p, (-0.40, 1.14), (-0.30, 1.24), 0.40, 0.38, hair, Mat::Hair);
            tuft(&mut p, (-0.48, 0.90), (-0.12, 0.96), 0.14, 0.14, look.trim, Mat::Cloth);
            // Golden hairpin piercing the bun.
            tuft(&mut p, (-0.82, 0.96), (0.16, 1.44), 0.055, 0.04, [248, 210, 86], Mat::Metal);
        }
        Hair::Hood => {
            tuft(&mut p, (-0.18, 0.52), (0.30, 0.64), 0.78, 0.52, look.top, Mat::Cloth);
            tuft(&mut p, (-0.56, 0.28), (-0.54, -0.68), 0.56, 0.42, look.top, Mat::Cloth);
            tuft(&mut p, (-0.22, -0.44), (0.64, -0.40), 0.44, 0.34, look.legs, Mat::Cloth);
            // Trailing hood scarf tails (forehead metal plate rendered in foreground accessories layer).
            tuft(&mut p, (-0.84, 0.20), (-1.78, -0.46), 0.17, 0.05, look.legs, Mat::Cloth);
            tuft(&mut p, (-0.80, 0.04), (-1.52, -0.92), 0.15, 0.04, shade(look.legs, 0.85), Mat::Cloth);
        }
    }

    p
}

/// Thin foreground accessories (headbands, prayer beads, metal forehead plate, dog tags)
/// rendered in their own layer so thicker trunk/skull capsules cannot swallow them.
fn accessories(f: &Frame, look: &Look, p: Pose) -> Part {
    let mut part = Part::new(1.0, 0);
    let b = look.bulk;
    let (up, side) = axes(p.hip, p.chest);
    let off = |q: P, a: f32, s: f32| (q.0 + up.0 * a + side.0 * s, q.1 + up.1 * a + side.1 * s);
    let neck = off(p.chest, 11.2, 1.0);
    let head_c = off(neck, 4.5, 0.6);
    let r = 6.1;
    let q = |x: f32, y: f32| (head_c.0 + x * r, head_c.1 + y * r);

    if look.headband {
        let hb_c = [226, 44, 42];
        part.add(f, q(-0.76, 0.44), q(0.66, 0.39), 0.14 * r, 0.13 * r, hb_c, Mat::Cloth);
        part.add(f, q(-0.78, 0.42), q(-0.90, 0.36), 0.19 * r, 0.17 * r, shade(hb_c, 0.80), Mat::Cloth);
        part.add(f, q(-0.88, 0.36), q(-1.86, -0.10), 0.14 * r, 0.04 * r, hb_c, Mat::Cloth);
        part.add(f, q(-0.86, 0.28), q(-1.58, -0.48), 0.12 * r, 0.035 * r, shade(hb_c, 0.78), Mat::Cloth);
    }

    if look.style == Hair::Hood {
        // Crisp shinobi metallic forehead protector plate.
        part.add(f, q(0.14, 0.44), q(0.68, 0.40), 0.12 * r, 0.11 * r, [202, 212, 232], Mat::Metal);
        part.mark(f, q(0.24, 0.43), q(0.58, 0.41), 0.045 * r, 0.04 * r, [70, 82, 108], Mat::Metal, 0.75);
    }

    if look.outfit == Outfit::Monk {
        // Carved crimson prayer beads draped across BONZEN's neck and chest.
        for i in 0..9 {
            let t = i as f32 / 8.0;
            let a = 7.4 - (1.0 - (2.0 * t - 1.0).powi(2)) * 5.2;
            let s = -4.2 * b + t * 11.4 * b;
            let bead = off(p.chest, a, s);
            part.add(f, bead, plus(bead, 0.2, -0.2), 1.65, 1.65, [198, 40, 34], Mat::Leather);
        }
    }

    if look.outfit == Outfit::Tactical && look.name == "DUKE" {
        // Silver metallic dog tags hanging over vest.
        part.add(f, off(p.chest, 5.2, 1.6), off(p.chest, 0.6, 4.6), 0.36, 0.36, [210, 218, 232], Mat::Metal);
        part.add(f, off(p.chest, 0.6, 4.8), off(p.chest, -1.8, 5.2), 1.15, 0.95, [224, 232, 246], Mat::Metal);
    }

    part
}

/// Optional trailing flowing cloth layer behind the figure (ninja scarf).
fn cape_layer(f: &Frame, look: &Look, chest: P) -> Part {
    let mut p = Part::new(0.82, 1);
    if look.outfit == Outfit::Ninja {
        let sc = [196, 42, 62];
        p.add(f, plus(chest, -4.0, 9.5), plus(chest, -22.0, 1.0), 3.4, 2.2, sc, Mat::Cloth);
        p.add(f, plus(chest, -22.0, 1.0), plus(chest, -38.0, -8.0), 2.2, 0.7, shade(sc, 0.8), Mat::Cloth);
    }
    p
}

/// The parts of a figure, farthest first.
fn parts(f: &Frame, look: &Look, p: Pose) -> [Part; 8] {
    let b = look.bulk;
    let (up, side) = axes(p.hip, p.chest);
    let off = |q: P, a: f32, s: f32| (q.0 + up.0 * a + side.0 * s, q.1 + up.1 * a + side.1 * s);
    let neck = off(p.chest, 11.2, 1.0);
    [
        cape_layer(f, look, p.chest),
        arm(f, look, off(p.chest, 3.0, -6.8 * b), p.hand_b, 0.72),
        leg(f, look, off(p.hip, 0.0, -3.2 * b), p.foot_b, 0.74),
        leg(f, look, off(p.hip, 0.0, 3.2 * b), p.foot_f, 1.0),
        trunk(f, look, p.hip, p.chest),
        head(f, look, off(neck, 4.5, 0.6), 6.1),
        accessories(f, look, p),
        arm(f, look, off(p.chest, 1.5, 6.4 * b), p.hand_f, 1.0),
    ]
}

fn render(cv: &mut Canvas, look: &Look, pose: Pose, origin: P, s: f32, dir: f32, clip_y: i32) {
    let (sin, cos) = (pose.turn * std::f32::consts::FRAC_PI_2).sin_cos();
    let frame = Frame { origin, s: s * look.tall, dir, pivot: (pose.hip.0, pose.hip.1.max(14.0)), sin, cos };
    let reach = (150.0 * frame.s) as i32;
    let (w, h) = (reach * 2, reach * 2);
    let built = parts(&frame, look, pose);
    SCRATCH.with(|cell| {
        let mut sc = cell.borrow_mut();
        let n = (w * h) as usize;
        let mut mask_px = std::mem::take(&mut sc.mask_px);
        mask_px.clear();
        mask_px.resize(n, 0);
        let mut mask = Mask { x0: origin.0 as i32 - reach, y0: origin.1 as i32 - reach - reach / 3, w, h, px: &mut mask_px };
        for part in &built {
            paint(cv, part, &mut mask, &mut sc, clip_y);
        }
        sc.mask_px = mask_px;
    });
}

/// Draws a fighter standing at (`x`, `floor`) in game units, facing right unless `flip`.
pub fn draw(cv: &mut Canvas, look: &Look, pose: Pose, x: f32, floor: f32, flip: bool) {
    draw_sized(cv, look, pose, x, floor, 1.0, flip);
}

/// The same at another size, for onlookers.
pub fn draw_sized(cv: &mut Canvas, look: &Look, pose: Pose, x: f32, floor: f32, size: f32, flip: bool) {
    let s = SCALE as f32;
    render(cv, look, pose, (x * s, floor * s), size * s, if flip { -1.0 } else { 1.0 }, cv.h);
}
