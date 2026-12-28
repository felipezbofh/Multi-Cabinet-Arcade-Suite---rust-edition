//! Shape drawing at full resolution, used by the high-resolution figures.

use super::assets::Rgb;
use super::game::{DkongJrGame, RENDER_SCALE};

/// Dark rim drawn around most parts so that they read against each other.
pub const RIM: Rgb = [40, 14, 8];

/// Coordinates are relative to (`x`, `y`) in playfield units. `dir` mirrors
/// left to right, `up` mirrors top to bottom and `size` scales the figure.
pub struct Pen<'a> {
    game: &'a mut DkongJrGame,
    x: f32,
    y: f32,
    pub dir: f32,
    pub up: f32,
    pub size: f32,
}

impl Pen<'_> {
    fn place(&self, p: (f32, f32)) -> (f32, f32) {
        (self.x + p.0 * self.dir * self.size, self.y + p.1 * self.up * self.size)
    }

    /// Fills every pixel within `r` of the segment, stretched vertically by `tall`.
    pub fn blob(&mut self, a: (f32, f32), b: (f32, f32), r: f32, tall: f32, c: Rgb) {
        let k = RENDER_SCALE as f32;
        let ((ax, ay), (bx, by), r) = (self.place(a), self.place(b), r * self.size);
        let (vx, vy) = (bx - ax, by - ay);
        let len2 = (vx * vx + vy * vy).max(1e-6);
        for py in ((ay.min(by) - r * tall) * k).floor() as i32..=((ay.max(by) + r * tall) * k).ceil() as i32 {
            for px in ((ax.min(bx) - r) * k).floor() as i32..=((ax.max(bx) + r) * k).ceil() as i32 {
                let (lx, ly) = ((px as f32 + 0.5) / k, (py as f32 + 0.5) / k);
                let t = (((lx - ax) * vx + (ly - ay) * vy) / len2).clamp(0.0, 1.0);
                let (dx, dy) = (lx - ax - t * vx, (ly - ay - t * vy) / tall);
                if dx * dx + dy * dy <= r * r {
                    self.game.hput(px, py, c);
                }
            }
        }
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), r: f32, c: Rgb) {
        self.blob(a, b, r, 1.0, c);
    }

    pub fn oval(&mut self, at: (f32, f32), rx: f32, ry: f32, c: Rgb) {
        self.blob(at, at, rx, ry / rx, c);
    }

    pub fn outlined(&mut self, at: (f32, f32), rx: f32, ry: f32, c: Rgb) {
        self.oval(at, rx + 0.5, ry + 0.5, RIM);
        self.oval(at, rx, ry, c);
    }

    /// A thick rimmed stroke through the points.
    pub fn tube(&mut self, points: &[(f32, f32)], r: f32, c: Rgb) {
        for (r, c) in [(r + 0.5, RIM), (r, c)] {
            for w in points.windows(2) {
                self.line(w[0], w[1], r, c);
            }
        }
    }

    /// A filled convex or concave polygon.
    pub fn poly(&mut self, points: &[(f32, f32)], c: Rgb) {
        let k = RENDER_SCALE as f32;
        let pts: Vec<(f32, f32)> = points.iter().map(|&p| self.place(p)).collect();
        let (top, bottom) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        for py in (top * k).floor() as i32..=(bottom * k).ceil() as i32 {
            let y = (py as f32 + 0.5) / k;
            let mut cuts: Vec<f32> = (0..pts.len())
                .filter_map(|i| {
                    let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                    ((a.1 <= y) != (b.1 <= y)).then(|| a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
                })
                .collect();
            cuts.sort_by(f32::total_cmp);
            for span in cuts.chunks_exact(2) {
                for px in (span[0] * k).round() as i32..(span[1] * k).round() as i32 {
                    self.game.hput(px, py, c);
                }
            }
        }
    }
}

impl DkongJrGame {
    pub(crate) fn pen(&mut self, x: f32, y: f32) -> Pen<'_> {
        Pen { game: self, x, y, dir: 1.0, up: 1.0, size: 1.0 }
    }
}
