//! Ten backdrops and the bonus-round hall. Each is painted once into layers, which
//! are then slid at different speeds as the camera (`cam`, 0 to 240) moves.

use std::cell::RefCell;
use std::rc::Rc;

use super::canvas::{fbm, mix, noise, shade, Canvas, Rgb, FB_HEIGHT, FB_WIDTH, SCALE};
use super::puppet::{self, Pose};
use super::roster::{Hair, Look, Outfit};

const HORIZON: i32 = 168;
/// Where the floor's vanishing lines meet, above its visible edge.
const VANISH: f32 = 132.0;

fn hash(n: i32) -> u32 {
    let mut x = (n as u32).wrapping_mul(2_654_435_761).wrapping_add(12_345);
    x ^= x >> 13;
    x = x.wrapping_mul(1_274_126_177);
    x ^ (x >> 16)
}

/// A picture wider than the screen, scrolled at `rate` times the camera.
struct Sheet {
    w: i32,
    px: Vec<u8>,
    rate: f32,
}

impl Sheet {
    /// Paints a sheet just wide enough for its speed. `f` gets the width in game units.
    fn new(rate: f32, f: impl FnOnce(&mut Canvas, i32)) -> Self {
        let units = 384 + (240.0 * rate).ceil() as i32 + 2;
        let w = units * SCALE;
        let mut px = vec![0; (w * FB_HEIGHT as i32) as usize * 4];
        f(&mut Canvas { fb: &mut px, w, h: FB_HEIGHT as i32 }, units);
        Self { w, px, rate }
    }

    fn row(&self, cv: &mut Canvas, y: i32, shift: i32) {
        let shift = shift.clamp(0, self.w - FB_WIDTH as i32);
        let src = &self.px[((y * self.w + shift) * 4) as usize..][..FB_WIDTH * 4];
        let dst = &mut cv.fb[(y * cv.w * 4) as usize..][..FB_WIDTH * 4];
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            match s[3] {
                0 => {}
                255 => d.copy_from_slice(s),
                a => {
                    for i in 0..3 {
                        d[i] = ((u16::from(d[i]) * u16::from(255 - a) + u16::from(s[i]) * u16::from(a)) / 255) as u8;
                    }
                    d[3] = 255;
                }
            }
        }
    }

    fn draw(&self, cv: &mut Canvas, cam: f32) {
        let shift = (cam * self.rate * SCALE as f32) as i32;
        for y in 0..FB_HEIGHT as i32 {
            self.row(cv, y, shift);
        }
    }
}

struct Stage {
    /// Sky, then scenery from far to near.
    layers: Vec<Sheet>,
    floor: Sheet,
}

// ---- brushes ---------------------------------------------------------------

/// Roughens what is already painted inside a box.
fn grain(cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, size: f32, amount: f32) {
    for yy in (y * SCALE).max(0)..((y + h) * SCALE).min(cv.h) {
        for xx in (x * SCALE).max(0)..((x + w) * SCALE).min(cv.w) {
            let o = (yy * cv.w + xx) as usize * 4;
            if cv.fb[o + 3] > 0 {
                let k = 1.0 + (fbm(xx as f32 / size, yy as f32 / size) - 0.5) * amount;
                for v in &mut cv.fb[o..o + 3] {
                    *v = (f32::from(*v) * k).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Thins everything painted on a sheet towards the colour of the air.
fn haze(cv: &mut Canvas, air: Rgb, amount: f32) {
    for p in cv.fb.chunks_exact_mut(4) {
        if p[3] > 0 {
            let c = mix([p[0], p[1], p[2]], air, amount);
            p[..3].copy_from_slice(&c);
        }
    }
}

fn clouds(cv: &mut Canvas, top: i32, bottom: i32, lit: Rgb, shadow: Rgb, cover: f32) {
    for y in top * SCALE..bottom * SCALE {
        let band = ((y - top * SCALE) as f32 / ((bottom - top) * SCALE) as f32 * std::f32::consts::PI).sin();
        for x in 0..cv.w {
            let (u, v) = (x as f32 / 190.0, y as f32 / 62.0);
            let d = fbm(u, v) * 0.8 + fbm(u * 3.0, v * 3.0) * 0.2;
            let a = ((d - (1.0 - cover)) * 4.0).clamp(0.0, 1.0) * band;
            if a > 0.0 {
                // Brighter where the cloud thins towards the light above.
                let above = fbm(u, v - 0.22);
                cv.blend(x, y, mix(shadow, lit, 0.55 + (d - above) * 3.5), a);
            }
        }
    }
}

/// A mountain range with shaded slopes.
fn range(cv: &mut Canvas, base: i32, height: f32, scale: f32, seed: f32, c: Rgb, snow: bool) {
    let s = SCALE as f32;
    let line = |x: f32| {
        let n = noise(x / scale + seed, seed) * 0.7 + noise(x / scale * 3.0, seed + 9.0) * 0.22 + noise(x / scale * 9.0, 3.0) * 0.08;
        base as f32 - height * n
    };
    for x in 0..cv.w {
        let u = x as f32 / s;
        let top = line(u);
        let slope = line(u + 2.0) - line(u - 2.0);
        for y in (top * s) as i32..base * SCALE {
            let depth = y as f32 / s - top;
            let rock = fbm(x as f32 / 22.0 - depth * 0.12, y as f32 / 30.0);
            let mut col = shade(c, 1.0 + slope.clamp(-2.0, 2.0) * 0.11 + (rock - 0.5) * 0.35);
            if snow && top < base as f32 - height * 0.5 && depth < 9.0 + rock * 14.0 - 7.0 {
                col = shade([232, 238, 252], 1.0 + slope.clamp(-2.0, 1.0) * 0.1);
            }
            cv.dot(x, y, col);
        }
    }
}

/// A shaded wall of bricks or stone blocks.
fn masonry(cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, c: Rgb, mortar: Rgb, bw: i32, bh: i32) {
    let s = SCALE;
    for yy in (y * s).max(0)..((y + h) * s).min(cv.h) {
        let row = (yy - y * s) / (bh * s);
        for xx in (x * s).max(0)..((x + w) * s).min(cv.w) {
            let ox = xx - x * s + (row % 2) * bw * s / 2;
            let (ex, ey) = (ox % (bw * s), (yy - y * s) % (bh * s));
            let tone = (hash(ox / (bw * s) * 57 + row * 131) % 100) as f32 / 100.0;
            let mut col = shade(c, 0.82 + tone * 0.34 + (noise(xx as f32 / 3.0, yy as f32 / 3.0) - 0.5) * 0.22);
            if ex < 2 || ey < 2 {
                col = mortar;
            } else if ey < 4 || ex < 4 {
                col = shade(col, 1.18);
            } else if ey > bh * s - 3 {
                col = shade(col, 0.76);
            }
            // The foot of a wall sits in shadow.
            let low = ((yy - y * s) as f32 / (h * s) as f32 - 0.6).max(0.0);
            cv.dot(xx, yy, shade(col, 1.0 - low * 0.6));
        }
    }
}

/// An upright lit from the left, like a post or a column.
fn column(cv: &mut Canvas, x: f32, top: i32, bottom: i32, width: f32, c: Rgb) {
    let s = SCALE as f32;
    for xx in (x * s) as i32..((x + width) * s) as i32 {
        let t = (xx as f32 - x * s) / (width * s) * 2.0 - 1.0;
        let light = 0.45 + 0.8 * (1.0 - t * t).max(0.0).sqrt() - t * 0.28;
        for y in top * SCALE..bottom * SCALE {
            let g = 0.92 + noise(xx as f32 / 2.0, y as f32 / 26.0) * 0.16;
            cv.dot(xx, y, shade(c, light * g));
        }
    }
}

/// A tiled roof with upturned eaves.
fn roof(cv: &mut Canvas, cx: f32, eave: f32, half: f32, rise: f32, c: Rgb) {
    let s = SCALE as f32;
    for x in ((cx - half) * s) as i32..((cx + half) * s) as i32 {
        let t = ((x as f32 / s - cx) / half).abs().min(1.0);
        let top = eave - rise * (1.0 - t).powf(0.7) - 1.5 - t.powi(6) * 6.0;
        let bottom = eave - t.powi(4) * 5.0;
        for y in (top * s) as i32..(bottom * s) as i32 + SCALE * 2 {
            let ridge = (x as f32 / s * 1.6).sin();
            let down = (y as f32 - top * s) / ((bottom - top) * s).max(1.0);
            let mut col = shade(c, 0.9 + ridge * 0.22 + 0.45 * (1.0 - down).max(0.0) - 0.1);
            if y as f32 > bottom * s {
                col = shade(c, 0.35);
            }
            cv.dot(x, y, col);
        }
    }
}

fn pagoda(cv: &mut Canvas, x: f32, base: i32, tiers: i32, wall: Rgb, tiles: Rgb) {
    for t in 0..tiers {
        let y = base - t * 24;
        let half = 28.0 - t as f32 * 4.5;
        masonry(cv, (x - half + 8.0) as i32, y - 20, ((half - 8.0) * 2.0) as i32, 20, wall, shade(wall, 0.6), 9, 4);
        for k in [-1.0, 0.0, 1.0] {
            column(cv, x + k * (half - 9.0) - 1.0, y - 19, y, 2.5, shade(wall, 0.7));
        }
        roof(cv, x, (y - 16) as f32, half + 6.0, 10.0, tiles);
    }
    column(cv, x - 1.0, base - tiers * 24 - 18, base - tiers * 24 - 4, 2.0, [200, 170, 80]);
}

/// A clump of leaves or blossom built from many small lit dabs.
fn foliage(cv: &mut Canvas, cx: f32, cy: f32, rx: f32, ry: f32, dark: Rgb, light: Rgb, seed: i32) {
    let count = (rx * ry * 0.55) as i32;
    for i in 0..count {
        let (a, b) = (hash(seed + i * 3), hash(seed + i * 3 + 1));
        let angle = (a % 6283) as f32 / 1000.0;
        let reach = ((b % 1000) as f32 / 1000.0).sqrt();
        let (dx, dy) = (angle.cos() * reach, angle.sin() * reach);
        let lit = (0.5 - dy * 0.55 - dx * 0.25 + (i as f32 / count as f32 - 0.5) * 0.5).clamp(0.0, 1.0);
        let r = 1.2 + (a / 7000 % 16) as f32 / 10.0;
        cv.ellipse(cx + dx * rx, cy + dy * ry, r, r * 0.8, mix(dark, light, lit), 0.95);
    }
}

/// Spectators, drawn with the same body model as the fighters.
fn crowd(cv: &mut Canvas, units: i32, feet: f32, gap: i32, seed: i32) {
    const NAMES: &str = "";
    let skins: [Rgb; 3] = [[222, 172, 134], [182, 124, 86], [118, 78, 56]];
    let shirts: [Rgb; 6] = [[160, 60, 62], [58, 96, 146], [186, 156, 72], [76, 120, 84], [130, 84, 140], [170, 170, 166]];
    let styles = [Hair::Short, Hair::Cap, Hair::Long, Hair::Bun, Hair::Bald, Hair::Short];
    for i in 0..units / gap + 1 {
        let h = hash(seed + i * 17) as usize;
        let look = Look {
            name: NAMES,
            skin: skins[h % 3],
            hair: [[30, 22, 20], [90, 58, 36], [180, 140, 80]][h / 3 % 3],
            style: styles[h / 9 % 6],
            outfit: Outfit::Casual,
            eye: [52, 38, 30],
            headband: false,
            scar: false,
            top: shirts[h / 54 % 6],
            legs: [56, 56, 70],
            trim: shirts[h / 324 % 6],
            sleeves: true,
            shorts: false,
            beard: h / 7 % 5 == 0,
            bulk: 0.95 + (h % 7) as f32 * 0.04,
            tall: 0.94 + (h % 11) as f32 * 0.012,
        };
        let base = puppet::STANCE;
        let relaxed = Pose { hand_f: (12.0, 46.0), hand_b: (-12.0, 46.0), foot_f: (7.0, 0.0), foot_b: (-7.0, 0.0), hip: (0.0, 47.0), chest: (1.0, 73.0), ..base };
        let cheering = Pose { hand_f: (16.0, 108.0), ..relaxed };
        let pose = if h % 6 == 0 { cheering } else { relaxed };
        puppet::draw_sized(cv, &look, pose, (i * gap + (h % 9) as i32) as f32, feet + (h / 11 % 5) as f32, 0.56, h % 2 == 0);
    }
}

#[derive(Clone, Copy)]
enum Ground {
    Flagstones,
    Boards,
    Dirt,
    Grass,
    Sand,
    Marble,
}

/// The floor in perspective. Rows nearer the viewer scroll faster.
fn floor(kind: Ground, a: Rgb, b: Rgb) -> Sheet {
    Sheet::new(1.25, |cv, units| {
        let s = SCALE as f32;
        for y in HORIZON * SCALE..cv.h {
            let fy = y as f32 / s;
            // Distance into the scene, 1.0 at the fighters' feet.
            let z = (208.0 - VANISH) / (fy - VANISH);
            let rate = 1.0 / z;
            for x in 0..cv.w {
                // Position on the ground, so that lines run to the vanishing point.
                let wx = (x as f32 / s - 120.0 * rate - 192.0) * z;
                let wz = z * 150.0;
                let n = fbm(wx / 7.0, wz / 7.0);
                let fine = noise(wx * 1.4, wz * 1.4) - 0.5;
                let col = match kind {
                    Ground::Flagstones | Ground::Marble => {
                        let size = if matches!(kind, Ground::Marble) { 54.0 } else { 38.0 };
                        let row = (wz / 30.0).floor() as i32;
                        let gx = wx / size + if row % 2 == 0 { 0.5 } else { 0.0 };
                        let (ex, ez) = (gx - gx.floor(), wz / 30.0 - row as f32);
                        let tone = (hash(gx.floor() as i32 * 31 + row * 7) % 100) as f32 / 100.0;
                        let mut col = shade(a, 0.86 + tone * 0.22 + (n - 0.5) * 0.35 + fine * 0.14);
                        if matches!(kind, Ground::Marble) {
                            let vein = (1.0 - (fbm(wx / 26.0, wz / 26.0) - 0.5).abs() * 14.0).max(0.0);
                            col = mix(col, b, vein * 0.7);
                        }
                        if ex < 1.4 / size || ez < 0.05 * z {
                            col = shade(b, 0.75);
                        } else if ex < 3.0 / size || ez < 0.12 * z {
                            col = shade(col, 1.16);
                        }
                        col
                    }
                    Ground::Boards => {
                        let plank = (wx / 22.0).floor() as i32;
                        let ex = wx / 22.0 - plank as f32;
                        let tone = (hash(plank * 13) % 100) as f32 / 100.0;
                        let wood = noise(wx / 1.7, wz / 40.0 + plank as f32 * 9.0);
                        let mut col = mix(b, a, 0.35 + wood * 0.75 + (tone - 0.5) * 0.4 + fine * 0.2);
                        let joint = (wz + (hash(plank) % 100) as f32) % 90.0;
                        if ex < 0.07 || joint < 1.4 * z {
                            col = shade(b, 0.55);
                        }
                        col
                    }
                    Ground::Dirt | Ground::Sand => {
                        let ripple = if matches!(kind, Ground::Sand) { (wz / 5.0 + n * 9.0).sin() * 0.05 } else { 0.0 };
                        let mut col = mix(b, a, n * 1.6 - 0.3 + fine * 0.5 + ripple * 3.0);
                        if hash((wx / 2.2) as i32 * 977 + (wz / 2.2) as i32) % 90 == 0 {
                            col = shade(col, if fine > 0.0 { 1.3 } else { 0.66 });
                        }
                        col
                    }
                    Ground::Grass => {
                        let blade = noise(wx * 1.6, wz / 4.0);
                        mix(b, a, n * 0.9 + (blade - 0.5) * 1.3 + 0.1)
                    }
                };
                // Far rows fade and darken; the middle of the stage catches the light.
                let far = ((fy - HORIZON as f32) / 30.0).clamp(0.0, 1.0);
                let side = ((x as f32 / s - units as f32 / 2.0) / units as f32).abs();
                cv.dot(x, y, shade(col, 0.6 + far * 0.45 - side * 0.25));
            }
        }
    })
}

// ---- the stages ------------------------------------------------------------

fn sky(top: Rgb, bottom: Rgb, extra: impl FnOnce(&mut Canvas)) -> Sheet {
    Sheet::new(0.0, |cv, _| {
        cv.gradient(0, HORIZON + 1, top, bottom);
        extra(cv);
    })
}

fn build(stage: usize) -> Stage {
    let mut layers = Vec::new();
    let ground;
    match stage % 10 {
        // Japan: temple garden in spring.
        0 => {
            layers.push(sky([84, 140, 214], [236, 214, 220], |cv| cv.glow(300.0, 50.0, 110.0, 90.0, [255, 244, 224], 0.7)));
            layers.push(Sheet::new(0.06, |cv, _| clouds(cv, 8, 96, [255, 250, 250], [186, 188, 220], 0.45)));
            layers.push(Sheet::new(0.15, |cv, _| {
                range(cv, 168, 112.0, 90.0, 2.0, [112, 124, 170], true);
                haze(cv, [226, 214, 230], 0.28);
                range(cv, 168, 56.0, 60.0, 7.0, [92, 118, 122], false);
            }));
            layers.push(Sheet::new(0.45, |cv, units| {
                for i in 0..units / 250 + 1 {
                    pagoda(cv, (i * 250 + 96) as f32, 156, 4, [164, 78, 58], [58, 74, 90]);
                }
                for i in 0..units / 40 + 1 {
                    foliage(cv, (i * 40 + 8) as f32, 152.0, 30.0, 16.0, [34, 66, 50], [118, 160, 90], i * 71);
                }
                haze(cv, [226, 214, 230], 0.14);
            }));
            layers.push(Sheet::new(0.8, |cv, units| {
                masonry(cv, 0, 142, units, 27, [214, 202, 178], [150, 138, 122], 16, 7);
                roof(cv, units as f32 / 2.0, 145.0, units as f32, 4.0, [66, 80, 96]);
                for i in 0..units / 52 + 1 {
                    column(cv, (i * 52) as f32, 140, 169, 5.0, [150, 58, 44]);
                }
                for i in 0..units / 186 + 1 {
                    let x = (i * 186 + 34) as f32;
                    column(cv, x - 5.0, 80, 170, 11.0, [96, 66, 54]);
                    for (dx, dy, r) in [(-26.0, 78.0, 30.0), (4.0, 58.0, 34.0), (30.0, 80.0, 28.0), (0.0, 90.0, 24.0)] {
                        foliage(cv, x + dx, dy, r, r * 0.66, [172, 82, 126], [255, 222, 232], i * 40 + dx as i32);
                    }
                }
            }));
            ground = floor(Ground::Flagstones, [180, 170, 152], [112, 102, 94]);
        }
        // Japan: bamboo grove under the moon.
        1 => {
            layers.push(sky([6, 10, 34], [56, 80, 118], |cv| {
                for i in 0..130 {
                    let h = hash(i);
                    cv.ellipse((h % 384) as f32, (h / 400 % 100) as f32, 0.4, 0.4, [220, 228, 255], 0.3 + (h % 7) as f32 / 10.0);
                }
                cv.glow(284.0, 44.0, 70.0, 60.0, [190, 206, 255], 0.55);
                cv.ellipse(284.0, 44.0, 19.0, 19.0, [246, 244, 222], 1.0);
                grain(cv, 264, 24, 40, 40, 11.0, 0.3);
            }));
            layers.push(Sheet::new(0.06, |cv, _| clouds(cv, 20, 90, [120, 136, 180], [30, 38, 76], 0.36)));
            layers.push(Sheet::new(0.18, |cv, _| range(cv, 168, 90.0, 80.0, 4.0, [34, 52, 84], false)));
            for (rate, gap, width, c, mist) in [(0.35, 17, 3.5, [44, 84, 76], 0.45), (0.55, 31, 5.0, [60, 112, 78], 0.2), (0.85, 57, 7.5, [96, 140, 76], 0.0)] {
                layers.push(Sheet::new(rate, |cv, units| {
                    for i in 0..units / gap + 1 {
                        let h = hash(i + gap);
                        let x = (i * gap + (h % 11) as i32) as f32;
                        column(cv, x, 0, 169, width, c);
                        for y in ((18 + (h % 20) as i32)..168).step_by(30) {
                            cv.rect(x as i32 - 1, y, width as i32 + 2, 1, shade(c, 1.5));
                            cv.rect(x as i32 - 1, y + 1, width as i32 + 2, 1, shade(c, 0.45));
                        }
                        foliage(cv, x + 10.0, (h % 70) as f32 + 10.0, 17.0, 8.0, shade(c, 0.4), shade(c, 1.15), i * 91);
                    }
                    haze(cv, [56, 80, 118], mist);
                }));
            }
            ground = floor(Ground::Dirt, [96, 100, 78], [44, 52, 46]);
        }
        // USA: docks at sunset.
        2 => {
            layers.push(sky([54, 40, 108], [255, 158, 74], |cv| {
                cv.glow(96.0, 118.0, 150.0, 90.0, [255, 190, 90], 0.85);
                cv.ellipse(96.0, 116.0, 23.0, 23.0, [255, 232, 160], 1.0);
            }));
            layers.push(Sheet::new(0.06, |cv, _| clouds(cv, 14, 104, [255, 160, 120], [96, 56, 104], 0.46)));
            layers.push(Sheet::new(0.2, |cv, units| {
                // Water with the sun broken across it.
                for y in 130 * SCALE..169 * SCALE {
                    let down = (y - 130 * SCALE) as f32 / (39 * SCALE) as f32;
                    for x in 0..cv.w {
                        let wave = noise(x as f32 / (8.0 + down * 34.0), y as f32 / 3.0);
                        let glint = (1.0 - ((x as f32 / 3.0 - 116.0) / (16.0 + down * 60.0)).abs()).max(0.0);
                        let col = mix([188, 96, 96], [30, 38, 82], down + (wave - 0.5) * 0.9);
                        cv.dot(x, y, mix(col, [255, 214, 130], glint * ((wave - 0.45) * 3.0).clamp(0.0, 1.0)));
                    }
                }
                for i in 0..units / 210 + 1 {
                    let x = i * 210 + 190;
                    cv.tri((x, 133), (x + 128, 133), (x + 18, 148), [48, 32, 60]);
                    cv.tri((x + 128, 133), (x + 108, 148), (x + 18, 148), [48, 32, 60]);
                    cv.rect(x + 66, 116, 44, 17, [58, 40, 70]);
                    cv.rect(x + 84, 96, 8, 20, [66, 42, 66]);
                    for k in 0..6 {
                        cv.rect(x + 70 + k * 7, 121, 3, 3, [255, 206, 120]);
                    }
                }
            }));
            layers.push(Sheet::new(0.7, |cv, units| {
                for i in 0..units / 210 + 1 {
                    let x = i * 210;
                    let steel = [196, 146, 46];
                    column(cv, (x + 152) as f32, 34, 169, 4.0, steel);
                    column(cv, (x + 168) as f32, 34, 169, 4.0, steel);
                    for k in 0..8 {
                        cv.tri((x + 154, 40 + k * 16), (x + 156, 40 + k * 16), (x + 170, 56 + k * 16), shade(steel, 0.7));
                    }
                    cv.panel(x + 84, 38, 100, 5, shade(steel, 1.2), shade(steel, 0.6));
                    cv.rect(x + 96, 43, 1, 44, [34, 28, 40]);
                    cv.rect(x + 91, 86, 11, 7, [60, 52, 60]);
                    for k in 0..3 {
                        let c = [[164, 64, 50], [52, 104, 126], [92, 122, 72]][((i + k) % 3) as usize];
                        let (bx, by) = (x + k * 34 - (k / 2) * 51, 142 - (k / 2) * 28);
                        cv.panel(bx, by, 48, 27, shade(c, 1.25), shade(c, 0.62));
                        for rib in (3..47).step_by(5) {
                            cv.rect(bx + rib, by + 2, 1, 23, shade(c, 0.6));
                            cv.rect(bx + rib + 1, by + 2, 1, 23, shade(c, 1.25));
                        }
                        cv.frame(bx, by, 48, 27, shade(c, 0.45));
                        grain(cv, bx, by, 48, 27, 9.0, 0.45);
                    }
                }
            }));
            ground = floor(Ground::Boards, [178, 126, 86], [78, 50, 40]);
        }
        // USA: a neon street at night.
        3 => {
            layers.push(sky([8, 6, 24], [88, 46, 100], |cv| cv.glow(192.0, 160.0, 260.0, 90.0, [220, 100, 150], 0.45)));
            for (rate, gap, c, low) in [(0.2, 42, [44, 34, 72], 30), (0.45, 68, [30, 24, 52], 48)] {
                layers.push(Sheet::new(rate, |cv, units| {
                    for i in 0..units / gap + 1 {
                        let h = hash(i * 13 + gap);
                        let (x, top) = (i * gap, low + (h % 60) as i32);
                        cv.panel(x, top, gap - 6, 169 - top, shade(c, 1.3), shade(c, 0.75));
                        cv.rect(x, top, 1, 169 - top, shade(c, 1.9));
                        for wy in (top + 5..158).step_by(9) {
                            for wx in (4..gap - 11).step_by(8) {
                                let r = hash(wx + wy * 91 + i * 7);
                                let glass = if r % 3 == 0 { mix([255, 220, 130], [190, 220, 255], (r % 5) as f32 / 5.0) } else { shade(c, 0.6) };
                                cv.panel(x + wx, wy, 4, 5, glass, shade(glass, 0.7));
                            }
                        }
                    }
                }));
            }
            layers.push(Sheet::new(0.8, |cv, units| {
                for i in 0..units / 180 + 1 {
                    let x = i * 180;
                    let c = [[255, 70, 180], [70, 232, 232], [255, 188, 50]][(i % 3) as usize];
                    masonry(cv, x + 14, 74, 112, 95, [86, 52, 66], [46, 30, 44], 10, 5);
                    cv.panel(x + 26, 112, 56, 40, [255, 214, 150], [160, 92, 80]);
                    for k in 0..4 {
                        cv.rect(x + 26 + k * 18, 112, 2, 40, [30, 20, 30]);
                    }
                    cv.panel(x + 90, 110, 24, 59, [60, 40, 54], [22, 16, 28]);
                    cv.rect(x + 28, 82, 80, 22, [22, 14, 30]);
                    cv.glow((x + 68) as f32, 93.0, 70.0, 34.0, c, 0.55);
                    cv.frame(x + 30, 84, 76, 18, c);
                    cv.text(x + 40, 89, ["DINER", "MOTEL", "ARCADE"][(i % 3) as usize], 1, c);
                    column(cv, (x + 144) as f32, 108, 170, 3.0, [96, 96, 116]);
                    cv.glow((x + 146) as f32, 108.0, 34.0, 30.0, [255, 230, 160], 0.8);
                    cv.ellipse((x + 146) as f32, 108.0, 5.0, 4.0, [255, 246, 214], 1.0);
                }
                crowd(cv, units, 186.0, 24, 301);
            }));
            ground = floor(Ground::Flagstones, [88, 82, 104], [42, 36, 56]);
        }
        // China: market street hung with lanterns.
        4 => {
            layers.push(sky([226, 150, 104], [252, 226, 172], |cv| cv.glow(60.0, 40.0, 150.0, 100.0, [255, 240, 200], 0.7)));
            layers.push(Sheet::new(0.15, |cv, _| {
                range(cv, 150, 100.0, 46.0, 11.0, [150, 108, 112], false);
                haze(cv, [248, 210, 166], 0.45);
            }));
            layers.push(Sheet::new(0.55, |cv, units| {
                for i in 0..units / 130 + 1 {
                    let x = i * 130;
                    let wall = if i % 2 == 0 { [162, 62, 50] } else { [190, 142, 92] };
                    masonry(cv, x + 6, 76, 118, 93, wall, shade(wall, 0.6), 11, 5);
                    for k in 0..3 {
                        let wx = x + 17 + k * 36;
                        cv.panel(wx, 94, 24, 28, [96, 50, 36], [40, 20, 22]);
                        for bar in 1..4 {
                            cv.rect(wx + bar * 6, 94, 1, 28, [196, 150, 80]);
                        }
                        cv.rect(wx, 107, 24, 1, [196, 150, 80]);
                        cv.frame(wx - 1, 93, 26, 30, [110, 66, 40]);
                    }
                    let awning = if i % 2 == 0 { [236, 190, 72] } else { [62, 92, 148] };
                    cv.panel(x + 10, 127, 110, 10, shade(awning, 1.2), shade(awning, 0.55));
                    roof(cv, (x + 65) as f32, 80.0, 76.0, 20.0, [54, 108, 86]);
                }
                crowd(cv, units, 180.0, 22, 411);
            }));
            layers.push(Sheet::new(0.9, |cv, units| {
                for i in 0..units / 62 + 1 {
                    let (x, y) = ((i * 62 + 20) as f32, 46.0 + (i % 2) as f32 * 9.0);
                    cv.rect(x as i32, 0, 1, y as i32 - 8, [52, 34, 30]);
                    cv.glow(x, y, 24.0, 24.0, [255, 130, 60], 0.45);
                    cv.ellipse(x, y, 8.0, 7.0, [200, 40, 34], 1.0);
                    cv.ellipse(x - 2.0, y - 1.0, 4.0, 5.0, [255, 112, 70], 0.8);
                    for k in [-4, 0, 4] {
                        cv.rect((x as i32) + k, y as i32 - 6, 1, 12, [160, 26, 28]);
                    }
                    cv.panel(x as i32 - 4, y as i32 - 9, 9, 3, [255, 220, 110], [150, 108, 40]);
                    cv.panel(x as i32 - 4, y as i32 + 6, 9, 3, [255, 220, 110], [150, 108, 40]);
                    cv.rect(x as i32, y as i32 + 9, 1, 7, [236, 190, 72]);
                }
            }));
            ground = floor(Ground::Flagstones, [192, 152, 114], [122, 90, 72]);
        }
        // China: a shrine above the clouds.
        5 => {
            layers.push(sky([64, 116, 190], [214, 234, 236], |cv| cv.glow(320.0, 30.0, 120.0, 90.0, [255, 250, 230], 0.75)));
            layers.push(Sheet::new(0.1, |cv, _| {
                range(cv, 169, 160.0, 40.0, 5.0, [96, 128, 158], true);
                haze(cv, [204, 228, 236], 0.42);
            }));
            layers.push(Sheet::new(0.22, |cv, _| {
                range(cv, 169, 118.0, 34.0, 13.0, [68, 108, 106], false);
                haze(cv, [204, 228, 236], 0.2);
                clouds(cv, 100, 169, [250, 252, 255], [180, 200, 220], 0.62);
            }));
            layers.push(Sheet::new(0.6, |cv, units| {
                for i in 0..units / 300 + 1 {
                    pagoda(cv, (i * 300 + 186) as f32, 152, 3, [204, 172, 134], [168, 72, 52]);
                }
            }));
            layers.push(Sheet::new(0.85, |cv, units| {
                cv.panel(0, 148, units, 5, [200, 92, 70], [110, 40, 36]);
                cv.panel(0, 160, units, 4, [180, 78, 62], [100, 36, 34]);
                for i in 0..units / 38 + 1 {
                    let x = (i * 38) as f32;
                    column(cv, x, 144, 169, 6.0, [170, 66, 52]);
                    cv.ellipse(x + 3.0, 142.0, 4.5, 4.0, [226, 184, 92], 1.0);
                }
            }));
            ground = floor(Ground::Flagstones, [156, 162, 168], [94, 100, 112]);
        }
        // England: brick street outside a pub.
        6 => {
            layers.push(sky([92, 104, 128], [188, 192, 200], |_| {}));
            layers.push(Sheet::new(0.08, |cv, _| clouds(cv, 0, 100, [220, 222, 232], [96, 104, 128], 0.68)));
            layers.push(Sheet::new(0.35, |cv, units| {
                for i in 0..units / 82 + 1 {
                    let (x, top) = (i * 82, 46 + (hash(i) % 18) as i32);
                    masonry(cv, x, top, 68, 169 - top, [112, 98, 112], [82, 72, 88], 8, 4);
                    cv.tri((x - 3, top), (x + 34, top - 16), (x + 71, top), [62, 58, 74]);
                    masonry(cv, x + 12, top - 22, 9, 16, [122, 80, 74], [80, 62, 66], 5, 3);
                }
                haze(cv, [178, 184, 196], 0.3);
            }));
            layers.push(Sheet::new(0.8, |cv, units| {
                masonry(cv, 0, 76, units, 93, [148, 74, 56], [170, 140, 122], 14, 6);
                cv.panel(0, 72, units, 5, [180, 174, 170], [96, 90, 92]);
                for i in 0..units / 238 + 1 {
                    let x = i * 238;
                    cv.panel(x + 40, 100, 124, 69, [46, 88, 62], [22, 44, 34]);
                    cv.panel(x + 42, 101, 120, 14, [26, 52, 38], [18, 34, 28]);
                    cv.text(x + 62, 104, "THE ANCHOR", 1, [238, 206, 112]);
                    for k in 0..2 {
                        let wx = x + 49 + k * 72;
                        cv.panel(wx, 120, 36, 32, [255, 214, 130], [160, 96, 54]);
                        cv.rect(wx + 17, 120, 2, 32, [46, 30, 24]);
                        cv.rect(wx, 135, 36, 2, [46, 30, 24]);
                        cv.frame(wx - 1, 119, 38, 34, [70, 46, 30]);
                        cv.glow((wx + 18) as f32, 138.0, 34.0, 30.0, [255, 196, 90], 0.28);
                    }
                    cv.panel(x + 92, 122, 22, 47, [104, 66, 40], [52, 30, 22]);
                    cv.disc(x + 110, 146, 1, [240, 200, 90]);
                    column(cv, (x + 202) as f32, 88, 170, 3.0, [40, 42, 48]);
                    cv.glow((x + 203) as f32, 80.0, 34.0, 32.0, [255, 214, 130], 0.6);
                    cv.panel(x + 197, 72, 13, 15, [255, 240, 186], [230, 170, 80]);
                    cv.frame(x + 197, 72, 13, 15, [30, 32, 38]);
                }
                grain(cv, 0, 72, units, 97, 40.0, 0.3);
            }));
            ground = floor(Ground::Flagstones, [118, 116, 122], [62, 62, 74]);
        }
        // England: castle grounds.
        7 => {
            layers.push(sky([74, 140, 222], [216, 236, 248], |cv| cv.glow(70.0, 36.0, 100.0, 80.0, [255, 252, 232], 0.75)));
            layers.push(Sheet::new(0.07, |cv, _| clouds(cv, 6, 104, [255, 255, 255], [172, 190, 222], 0.48)));
            layers.push(Sheet::new(0.15, |cv, units| {
                range(cv, 169, 70.0, 110.0, 21.0, [98, 142, 108], false);
                haze(cv, [200, 224, 240], 0.3);
                for i in 0..units / 22 {
                    foliage(cv, (i * 22) as f32, 150.0 + (hash(i) % 10) as f32, 15.0, 13.0, [30, 70, 42], [112, 160, 80], i * 33);
                }
            }));
            layers.push(Sheet::new(0.35, |cv, units| {
                for i in 0..units / 320 + 1 {
                    let x = i * 320;
                    let stone = [164, 156, 146];
                    let mortar = [116, 108, 104];
                    masonry(cv, x + 76, 92, 180, 77, stone, mortar, 13, 6);
                    for m in 0..11 {
                        masonry(cv, x + 92 + m * 14, 85, 8, 8, stone, mortar, 13, 6);
                    }
                    for tx in [60, 140, 236] {
                        for m in 0..4 {
                            masonry(cv, x + tx + m * 8, 54, 6, 9, shade(stone, 1.1), mortar, 11, 9);
                        }
                        masonry(cv, x + tx, 62, 30, 107, shade(stone, 1.08), mortar, 11, 6);
                        cv.panel(x + tx + 12, 78, 6, 13, [20, 16, 26], [60, 52, 64]);
                        column(cv, (x + tx + 14) as f32, 32, 55, 1.5, [110, 92, 80]);
                        cv.tri((x + tx + 16, 32), (x + tx + 34, 37), (x + tx + 16, 44), [196, 46, 46]);
                    }
                    cv.ellipse((x + 195) as f32, 138.0, 14.0, 14.0, [56, 40, 36], 1.0);
                    cv.panel(x + 181, 138, 28, 31, [56, 40, 36], [30, 20, 22]);
                }
                haze(cv, [200, 224, 240], 0.12);
            }));
            layers.push(Sheet::new(0.75, |cv, units| {
                crowd(cv, units, 180.0, 23, 723);
                cv.panel(0, 160, units, 3, [150, 108, 70], [90, 62, 40]);
                for i in 0..units / 34 + 1 {
                    column(cv, (i * 34) as f32, 156, 172, 3.5, [130, 92, 60]);
                }
            }));
            ground = floor(Ground::Grass, [128, 176, 78], [62, 106, 52]);
        }
        // Thailand: a beach at midday.
        8 => {
            layers.push(sky([28, 112, 214], [176, 226, 248], |cv| cv.glow(192.0, 0.0, 170.0, 100.0, [255, 255, 236], 0.6)));
            layers.push(Sheet::new(0.07, |cv, _| clouds(cv, 14, 108, [255, 255, 255], [168, 196, 230], 0.42)));
            layers.push(Sheet::new(0.12, |cv, units| {
                for i in 0..units / 170 + 1 {
                    let x = (i * 170 + 90) as f32;
                    foliage(cv, x, 110.0, 44.0, 20.0, [36, 94, 80], [124, 176, 116], i * 19);
                    column(cv, x - 26.0, 108, 114, 52.0, [110, 104, 90]);
                }
                haze(cv, [160, 212, 240], 0.28);
            }));
            layers.push(Sheet::new(0.3, |cv, _| {
                for y in 114 * SCALE..152 * SCALE {
                    let down = (y - 114 * SCALE) as f32 / (38 * SCALE) as f32;
                    for x in 0..cv.w {
                        let wave = fbm(x as f32 / (10.0 + down * 40.0), y as f32 / (2.0 + down * 5.0));
                        let mut col = mix([20, 100, 160], [96, 214, 204], down + (wave - 0.5) * 0.8);
                        if wave > 0.7 || (down > 0.9 && wave > 0.45) {
                            col = mix(col, [244, 252, 255], 0.85);
                        }
                        cv.dot(x, y, col);
                    }
                }
            }));
            layers.push(Sheet::new(0.75, |cv, units| {
                cv.panel(0, 150, units, 19, [240, 218, 160], [218, 188, 128]);
                grain(cv, 0, 150, units, 19, 3.0, 0.22);
                for i in 0..units / 190 + 1 {
                    let lean = (i % 2 * 2 - 1) as f32;
                    let x = (i * 190 + 46) as f32;
                    for k in 0..30 {
                        let t = k as f32 / 30.0;
                        let (px, py) = (x + lean * t * t * 16.0, 164.0 - t * 116.0);
                        cv.ellipse(px, py, 5.0 - t * 1.8, 3.4, if k % 2 == 0 { [146, 104, 68] } else { [112, 78, 52] }, 1.0);
                        cv.ellipse(px - 1.5, py, 2.0, 2.4, [178, 136, 90], 0.8);
                    }
                    let (tx, ty) = (x + lean * 16.0, 48.0);
                    for (n, (dx, dy)) in [(-50.0, 20.0), (-38.0, -12.0), (-6.0, -28.0), (30.0, -18.0), (50.0, 14.0), (14.0, 24.0)].iter().enumerate() {
                        for k in 0..18 {
                            let t = k as f32 / 18.0;
                            let (px, py) = (tx + dx * t, ty + dy * t * t - (1.0 - t) * t * 14.0);
                            let w = 9.0 * (1.0 - t) + 1.0;
                            let green = if n % 2 == 0 { [52, 138, 58] } else { [38, 112, 50] };
                            cv.ellipse(px, py + w * 0.3, 3.0, w * 0.55, shade(green, 0.75), 1.0);
                            cv.ellipse(px, py - w * 0.2, 3.0, w * 0.4, shade(green, 1.25), 1.0);
                        }
                    }
                    for dx in [-4.0, 3.0, 0.0] {
                        cv.ellipse(tx + dx, ty + 7.0, 4.0, 4.5, [124, 90, 48], 1.0);
                    }
                }
            }));
            ground = floor(Ground::Sand, [238, 208, 148], [182, 148, 100]);
        }
        // Thailand: the champion's court among golden spires.
        _ => {
            layers.push(sky([42, 12, 60], [246, 118, 62], |cv| cv.glow(192.0, 150.0, 210.0, 100.0, [255, 190, 90], 0.75)));
            layers.push(Sheet::new(0.06, |cv, _| clouds(cv, 10, 100, [250, 130, 96], [70, 26, 74], 0.42)));
            layers.push(Sheet::new(0.14, |cv, _| {
                range(cv, 169, 76.0, 74.0, 31.0, [88, 36, 76], false);
                haze(cv, [236, 110, 80], 0.2);
            }));
            layers.push(Sheet::new(0.35, |cv, units| {
                for i in 0..units / 92 + 1 {
                    let cx = (i * 92 + 40) as f32;
                    let h = 46 + (hash(i) % 40) as i32;
                    let gold = [214, 156, 60];
                    for k in 0..h + 40 {
                        let t = k as f32 / (h + 40) as f32;
                        let tier = 1.0 + 0.22 * ((k % 9 < 2) as i32 as f32);
                        let half = (22.0 * (1.0 - t).powf(1.6) + 0.6) * tier;
                        column(cv, cx - half, 160 - k, 161 - k, half * 2.0, if k % 9 < 2 { [255, 214, 120] } else { gold });
                    }
                }
                haze(cv, [236, 110, 80], 0.14);
            }));
            layers.push(Sheet::new(0.8, |cv, units| {
                masonry(cv, 0, 140, units, 29, [126, 50, 44], [80, 30, 34], 16, 7);
                cv.panel(0, 137, units, 5, [255, 214, 110], [150, 100, 36]);
                for i in 0..units / 150 + 1 {
                    let x = i * 150;
                    for px in [20, 116] {
                        column(cv, (x + px) as f32, 12, 170, 15.0, [158, 40, 46]);
                        for (y, h) in [(12, 8), (30, 3), (158, 11)] {
                            cv.panel(x + px - 3, y, 21, h, [255, 218, 116], [144, 94, 34]);
                        }
                    }
                    for f in 0..2 {
                        let fx = x + 58 + f * 36;
                        cv.panel(fx - 7, 141, 15, 7, [255, 214, 110], [130, 84, 30]);
                        column(cv, (fx - 2) as f32, 148, 170, 4.0, [190, 140, 60]);
                    }
                }
                cv.panel(0, 0, units, 13, [70, 22, 28], [130, 40, 40]);
                cv.panel(0, 12, units, 3, [255, 214, 110], [150, 100, 36]);
            }));
            ground = floor(Ground::Marble, [132, 66, 62], [226, 176, 96]);
        }
    }
    Stage { layers, floor: ground }
}

/// The training hall used by the bonus round.
fn build_dojo() -> Stage {
    let wall = Sheet::new(0.0, |cv, units| {
        masonry(cv, 0, 0, units, 169, [138, 100, 72], [96, 68, 52], 48, 9);
        for x in (0..384).step_by(64) {
            cv.panel(x + 6, 40, 52, 92, [236, 224, 192], [190, 172, 138]);
            grain(cv, x + 6, 40, 52, 92, 7.0, 0.2);
            for k in 1..4 {
                cv.rect(x + 6 + k * 13, 40, 2, 92, [104, 70, 50]);
            }
            for y in [40, 70, 100, 130] {
                cv.rect(x + 6, y, 52, 2, [104, 70, 50]);
            }
            column(cv, x as f32 - 2.0, 0, 169, 8.0, [94, 58, 40]);
        }
        cv.panel(0, 28, units, 10, [112, 72, 48], [56, 34, 24]);
        for x in [42.0, 342.0] {
            cv.glow(x, 62.0, 60.0, 56.0, [255, 170, 80], 0.55);
            cv.ellipse(x, 62.0, 9.0, 11.0, [214, 60, 40], 1.0);
            cv.ellipse(x - 2.0, 60.0, 4.0, 7.0, [255, 150, 90], 0.8);
        }
    });
    Stage { layers: vec![wall], floor: floor(Ground::Boards, [200, 156, 100], [112, 80, 50]) }
}

const DOJO: usize = 10;

thread_local! {
    static CACHE: RefCell<Option<(usize, Rc<Stage>)>> = const { RefCell::new(None) };
}

fn cached(key: usize) -> Rc<Stage> {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        match &*c {
            Some((k, stage)) if *k == key => stage.clone(),
            _ => {
                let stage = Rc::new(if key == DOJO { build_dojo() } else { build(key) });
                *c = Some((key, stage.clone()));
                stage
            }
        }
    })
}

fn show(cv: &mut Canvas, stage: &Stage, cam: f32) {
    for sheet in &stage.layers {
        sheet.draw(cv, cam);
    }
    let s = SCALE as f32;
    for y in HORIZON * SCALE..FB_HEIGHT as i32 {
        // The sheet was painted with the camera centred at 120.
        let rate = (y as f32 / s - VANISH) / (208.0 - VANISH);
        stage.floor.row(cv, y, ((120.0 * 1.25 + (cam - 120.0) * rate) * s) as i32);
    }
}

pub fn draw(cv: &mut Canvas, stage: usize, cam: f32, tick: u64) {
    let stage = stage % 10;
    show(cv, &cached(stage), cam);
    // Things that move.
    if stage == 9 {
        for i in -1..6 {
            for f in 0..2 {
                let x = (i * 150 + 58 + f * 36) as f32 - cam * 0.8;
                let flick = (hash((tick / 5) as i32 % 9973 + f + i * 3) % 5) as f32;
                cv.glow(x, 132.0, 26.0, 30.0, [255, 150, 50], 0.5);
                cv.ellipse(x, 135.0 - flick * 0.6, 4.0, 8.0 + flick, [255, 130, 36], 0.95);
                cv.ellipse(x, 137.0 - flick * 0.3, 2.2, 4.5 + flick * 0.5, [255, 236, 150], 1.0);
            }
        }
    }
}

/// The training hall used by the bonus round.
pub fn dojo(cv: &mut Canvas, _tick: u64) {
    show(cv, &cached(DOJO), 120.0);
}
