//! RGBA pictures and the drawing tools. Callers work in the game's 384x224 units;
//! everything is rasterised `SCALE` times finer.

use super::font::glyph_rows;

pub const SCREEN_WIDTH: usize = 384;
pub const SCREEN_HEIGHT: usize = 224;
pub const SCALE: i32 = 3;
pub const FB_WIDTH: usize = SCREEN_WIDTH * SCALE as usize;
pub const FB_HEIGHT: usize = SCREEN_HEIGHT * SCALE as usize;

pub type Rgb = [u8; 3];

/// Scales a colour; above 1.0 brightens.
pub fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (f32::from(v) * k).clamp(0.0, 255.0) as u8)
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t) as u8)
}

fn hash2(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

/// Smooth value noise in 0..1.
pub fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash2(ix, iy) + (hash2(ix + 1, iy) - hash2(ix, iy)) * sx;
    let b = hash2(ix, iy + 1) + (hash2(ix + 1, iy + 1) - hash2(ix, iy + 1)) * sx;
    a + (b - a) * sy
}

/// Several octaves of `noise`, still in 0..1.
pub fn fbm(x: f32, y: f32) -> f32 {
    noise(x, y) * 0.55 + noise(x * 2.1, y * 2.1) * 0.3 + noise(x * 4.3, y * 4.3) * 0.15
}

/// Borrowed view of an RGBA buffer, `w` x `h` fine pixels.
pub struct Canvas<'a> {
    pub fb: &'a mut [u8],
    pub w: i32,
    pub h: i32,
}

impl<'a> Canvas<'a> {
    pub fn screen(fb: &'a mut [u8]) -> Self {
        Self { fb, w: FB_WIDTH as i32, h: FB_HEIGHT as i32 }
    }

    /// Writes one fine pixel.
    #[inline]
    pub fn dot(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && x < self.w && y >= 0 && y < self.h {
            let o = (y * self.w + x) as usize * 4;
            self.fb[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }

    /// Lays a colour over one fine pixel with opacity `a`.
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if x >= 0 && x < self.w && y >= 0 && y < self.h && a > 0.004 {
            let o = (y * self.w + x) as usize * 4;
            let under = self.fb[o + 3];
            if under == 0 {
                // An empty layer: keep the colour and record how solid it is.
                self.fb[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], (a.min(1.0) * 255.0) as u8]);
            } else {
                let a = a.min(1.0);
                for i in 0..3 {
                    self.fb[o + i] = (f32::from(self.fb[o + i]) * (1.0 - a) + f32::from(c[i]) * a) as u8;
                }
                self.fb[o + 3] = under.max((a * 255.0) as u8);
            }
        }
    }

    pub fn clear(&mut self, c: Rgb) {
        for px in self.fb.chunks_exact_mut(4) {
            px.copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for yy in (y * SCALE).max(0)..((y + h) * SCALE).min(self.h) {
            for xx in (x * SCALE).max(0)..((x + w) * SCALE).min(self.w) {
                self.dot(xx, yy, c);
            }
        }
    }

    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c);
        self.rect(x + w - 1, y, 1, h, c);
    }

    /// A box shading from `top` to `bottom`.
    pub fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, top: Rgb, bottom: Rgb) {
        for yy in (y * SCALE).max(0)..((y + h) * SCALE).min(self.h) {
            let c = mix(top, bottom, (yy - y * SCALE) as f32 / (h * SCALE).max(1) as f32);
            for xx in (x * SCALE).max(0)..((x + w) * SCALE).min(self.w) {
                self.dot(xx, yy, c);
            }
        }
    }

    /// Darkens a box, for text panels.
    pub fn dim(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for yy in (y * SCALE).max(0)..((y + h) * SCALE).min(self.h) {
            for xx in (x * SCALE).max(0)..((x + w) * SCALE).min(self.w) {
                self.blend(xx, yy, [0, 0, 0], 0.72);
            }
        }
    }

    /// Top-to-bottom blend, dithered against banding.
    pub fn gradient(&mut self, y0: i32, y1: i32, top: Rgb, bottom: Rgb) {
        for y in (y0 * SCALE).max(0)..(y1 * SCALE).min(self.h) {
            let t = (y - y0 * SCALE) as f32 / ((y1 - y0) * SCALE).max(1) as f32;
            for x in 0..self.w {
                self.dot(x, y, mix(top, bottom, t + (hash2(x, y) - 0.5) / 60.0));
            }
        }
    }

    /// Smooth-edged ellipse in game units.
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb, alpha: f32) {
        let s = SCALE as f32;
        let (cx, cy, rx, ry) = (cx * s, cy * s, (rx * s).max(0.5), (ry * s).max(0.5));
        for y in (cy - ry - 1.0).max(0.0) as i32..=((cy + ry + 1.0) as i32).min(self.h - 1) {
            for x in (cx - rx - 1.0).max(0.0) as i32..=((cx + rx + 1.0) as i32).min(self.w - 1) {
                let d = (((x as f32 + 0.5 - cx) / rx).powi(2) + ((y as f32 + 0.5 - cy) / ry).powi(2)).sqrt();
                self.blend(x, y, c, alpha * ((1.0 - d) * rx.min(ry) + 0.5).clamp(0.0, 1.0));
            }
        }
    }

    /// Soft light or shadow, strongest in the middle.
    pub fn glow(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb, alpha: f32) {
        let s = SCALE as f32;
        let (cx, cy, rx, ry) = (cx * s, cy * s, (rx * s).max(1.0), (ry * s).max(1.0));
        for y in (cy - ry).max(0.0) as i32..=((cy + ry) as i32).min(self.h - 1) {
            for x in (cx - rx).max(0.0) as i32..=((cx + rx) as i32).min(self.w - 1) {
                let d = ((x as f32 - cx) / rx).powi(2) + ((y as f32 - cy) / ry).powi(2);
                if d < 1.0 {
                    self.blend(x, y, c, alpha * (1.0 - d) * (1.0 - d));
                }
            }
        }
    }

    pub fn disc(&mut self, cx: i32, cy: i32, r: i32, c: Rgb) {
        self.ellipse(cx as f32 + 0.5, cy as f32 + 0.5, r as f32 + 0.5, r as f32 + 0.5, c, 1.0);
    }

    /// Filled triangle.
    pub fn tri(&mut self, a: (i32, i32), b: (i32, i32), c: (i32, i32), col: Rgb) {
        let up = |p: (i32, i32)| (p.0 * SCALE, p.1 * SCALE);
        let (a, b, c) = (up(a), up(b), up(c));
        let edge = |p: (i32, i32), q: (i32, i32), x: i32, y: i32| (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0);
        for y in a.1.min(b.1).min(c.1).max(0)..=a.1.max(b.1).max(c.1).min(self.h - 1) {
            for x in a.0.min(b.0).min(c.0).max(0)..=a.0.max(b.0).max(c.0).min(self.w - 1) {
                let (u, v, w) = (edge(a, b, x, y), edge(b, c, x, y), edge(c, a, x, y));
                if (u >= 0 && v >= 0 && w >= 0) || (u <= 0 && v <= 0 && w <= 0) {
                    self.dot(x, y, col);
                }
            }
        }
    }

    pub fn text_width(s: &str, scale: i32) -> i32 {
        s.chars().count() as i32 * 8 * scale
    }

    /// Text with a one-step drop shadow.
    pub fn text(&mut self, x: i32, y: i32, s: &str, scale: i32, c: Rgb) {
        self.glyphs(x * SCALE + 2 * scale, y * SCALE + 2 * scale, s, scale, [16, 12, 24], [16, 12, 24]);
        self.glyphs(x * SCALE, y * SCALE, s, scale, shade(c, 1.25), shade(c, 0.78));
    }

    pub fn centered(&mut self, y: i32, s: &str, scale: i32, c: Rgb) {
        self.text((SCREEN_WIDTH as i32 - Self::text_width(s, scale)) / 2, y, s, scale, c);
    }

    fn glyphs(&mut self, x: i32, y: i32, s: &str, scale: i32, top: Rgb, bottom: Rgb) {
        let unit = scale * SCALE;
        for (i, ch) in s.chars().enumerate() {
            for (row, bits) in glyph_rows(ch).iter().enumerate() {
                let c = mix(top, bottom, row as f32 / 6.0);
                for col in 0..7 {
                    if bits & (0x40 >> col) != 0 {
                        let (px, py) = (x + (i as i32 * 8 + col) * unit, y + row as i32 * unit);
                        for yy in py..py + unit {
                            for xx in px..px + unit {
                                self.dot(xx, yy, c);
                            }
                        }
                    }
                }
            }
        }
    }
}
