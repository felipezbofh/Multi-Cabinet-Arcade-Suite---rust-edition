//! Everyone and everything that moves or can be collected, drawn at full resolution.

use super::assets::*;
use super::game::DkongJrGame;
use super::pen::{Pen, RIM};

const SKIN: Rgb = [250, 190, 150];
const HIDE: Rgb = [168, 72, 12];
const CHEST: Rgb = [242, 150, 40];
const INK: Rgb = [20, 10, 10];

fn eye(p: &mut Pen, at: (f32, f32), rx: f32, look: f32) {
    p.oval(at, rx, rx * 1.3, WHITE);
    p.oval((at.0 + look, at.1 + 0.2), rx * 0.55, rx * 0.75, INK);
}

impl DkongJrGame {
    /// Mario with `feet` on the ground; `whip` raises the arm.
    pub(crate) fn mario(&mut self, x: f32, feet: f32, dir: f32, whip: bool) {
        let mut p = self.pen(x, feet);
        p.dir = dir;
        for side in [-1.0, 1.0] {
            p.tube(&[(side * 1.5, -5.0), (side * 3.5, -1.8)], 1.4, BLUE);
            p.outlined((side * 4.2, -1.0), 2.3, 1.1, HIDE);
        }
        p.tube(&[(-2.0, -8.0), (-4.5, -6.0)], 1.2, RED);
        p.outlined((-5.0, -5.5), 1.2, 1.2, WHITE);
        p.outlined((-0.3, -7.5), 3.6, 3.8, RED);
        p.oval((-0.3, -5.8), 3.2, 2.4, BLUE);
        for side in [-1.0, 1.0] {
            p.line((side * 2.0 - 0.3, -9.5), (side * 1.6 - 0.3, -6.5), 0.6, BLUE);
            p.oval((side * 1.6 - 0.3, -6.8), 0.55, 0.55, YELLOW);
        }
        // Head: hair, face, nose, moustache, then the cap.
        p.outlined((0.0, -13.2), 3.8, 3.3, SKIN);
        p.oval((-2.6, -12.8), 1.6, 2.2, [90, 40, 10]);
        p.outlined((3.6, -12.6), 1.3, 1.1, SKIN);
        p.line((1.4, -11.3), (4.0, -11.2), 0.75, INK);
        eye(&mut p, (1.6, -13.6), 0.75, 0.2);
        p.outlined((-0.3, -16.0), 3.6, 1.9, RED);
        p.tube(&[(0.5, -15.2), (4.4, -15.0)], 0.5, RED);
        let (elbow, hand) = if whip { ((3.5, -11.0), (6.0, -13.5)) } else { ((3.0, -6.5), (5.8, -7.0)) };
        p.tube(&[(1.0, -9.0), elbow, hand], 1.2, RED);
        let tip = if whip { (7.8, -18.5) } else { (8.0, -3.0) };
        p.line(hand, tip, 0.4, WHITE);
        p.outlined(hand, 1.2, 1.2, WHITE);
    }

    /// Papa in his cage. `left` and `top` are the cage's corner; `tick` drives his fidgeting.
    pub(crate) fn cage(&mut self, left: f32, top: f32, tick: u32) {
        let t = tick as f32 / 60.0;
        let (sway, shake) = ((t * 2.1).sin(), (t * 4.4).sin());
        let blink = tick % 150 < 8;
        let mut p = self.pen(left + 24.0, top);
        for side in [-1.0, 1.0] {
            // Feet and legs.
            p.tube(&[(side * 6.0, 23.0), (side * 13.0, 26.0), (side * 15.0, 29.0)], 3.2, HIDE);
            p.outlined((side * 16.0, 30.0), 5.0, 2.2, SKIN);
            for toe in [-2.0, 0.5, 3.0] {
                p.line((side * 16.0 + toe, 30.0), (side * 16.0 + toe, 31.8), 0.25, RIM);
            }
        }
        p.outlined((sway * 0.5, 19.0), 11.0, 9.0, HIDE);
        p.oval((sway * 0.5, 18.0), 8.0, 4.0, CHEST);
        p.oval((sway * 0.5, 23.0), 5.5, 3.5, CHEST);
        p.line((sway * 0.5, 15.0), (sway * 0.5, 21.0), 0.4, HIDE);
        // Head.
        let (hx, hy) = (sway * 1.2, 9.5);
        p.outlined((hx, hy - 2.0), 7.5, 6.5, HIDE);
        p.outlined((hx - 2.6, hy - 1.0), 3.0, 3.0, SKIN);
        p.outlined((hx + 2.6, hy - 1.0), 3.0, 3.0, SKIN);
        p.outlined((hx, hy + 3.0), 6.0, 4.0, SKIN);
        p.oval((hx, hy + 0.5), 3.0, 2.0, SKIN);
        for side in [-1.0, 1.0] {
            let at = (hx + side * 2.3, hy - 1.0);
            if blink {
                p.line((at.0 - 1.0, at.1), (at.0 + 1.0, at.1), 0.3, INK);
            } else {
                eye(&mut p, at, 1.05, sway * 0.35);
            }
            p.line((hx + side * 4.6, hy - 4.0), (hx + side * 0.8, hy - 2.2), 0.65, RIM);
            p.oval((hx + side * 1.0, hy + 1.3), 0.55, 0.45, RIM);
        }
        p.line((hx - 3.0, hy + 4.4), (hx + 3.0, hy + 4.4), 0.45, RIM);
        // Arms reaching out to the bars, with tied wrists.
        for side in [-1.0, 1.0] {
            let fist = (side * 17.5, 7.0 + side * shake * 1.2);
            let wrist = (side * 17.0, 12.0 + side * shake * 0.8);
            p.tube(&[(side * 8.0, 15.0), (side * 15.0, 19.0), wrist, fist], 3.0, HIDE);
            p.outlined(fist, 3.8, 3.4, SKIN);
            for knuckle in [-1.6, 0.2, 2.0] {
                p.line((fist.0 + knuckle * side, fist.1 - 2.0), (fist.0 + knuckle * side, fist.1 + 0.5), 0.25, RIM);
            }
            p.tube(&[(wrist.0 - 3.0, wrist.1), (wrist.0 + 3.0, wrist.1)], 1.3, RED);
            for dot in [-2.0, 0.0, 2.0] {
                p.oval((wrist.0 + dot, wrist.1), 0.45, 0.45, WHITE);
            }
        }
        // The cage itself goes in front.
        let frame = [(-22.0, 0.5), (22.0, 0.5), (23.5, 2.0), (23.5, 31.0), (22.0, 32.5), (-22.0, 32.5), (-23.5, 31.0), (-23.5, 2.0), (-22.0, 0.5)];
        for (r, c) in [(1.1, PURPLE), (0.35, LILAC)] {
            for w in frame.windows(2) {
                p.line(w[0], w[1], r, c);
            }
        }
        for bar in [-8.8, 8.8] {
            p.line((bar, 1.0), (bar, 32.0), 0.5, LILAC);
        }
    }

    /// A walking snapjaw, facing `dir`.
    pub(crate) fn snapjaw_walking(&mut self, x: f32, feet: f32, dir: f32, blue: bool, t: f32) {
        let hide = if blue { BLUE } else { RED };
        let gape = 1.2 + 1.2 * (t * 0.4).sin();
        let step = (t * 0.35).sin() * 1.5;
        let mut p = self.pen(x, feet);
        p.dir = dir;
        for (hip, swing) in [(-2.5, step), (2.0, -step)] {
            p.tube(&[(hip, -3.5), (hip + swing, -0.8), (hip + swing + 1.5, -0.6)], 0.8, hide);
        }
        p.tube(&[(-3.0, -4.0), (-6.5, -3.5), (-8.0, -5.5)], 0.9, hide);
        p.outlined((-1.0, -4.5), 4.2, 2.6, hide);
        p.oval((-0.5, -3.6), 2.8, 1.2, YELLOW);
        // Jaws, then the eye bump.
        p.tube(&[(1.0, -6.5), (7.5, -6.8 - gape * 0.6)], 1.3, hide);
        p.tube(&[(1.0, -4.8), (6.8, -3.6 + gape * 0.5)], 0.8, hide);
        for tooth in [3.0, 4.6, 6.2] {
            p.poly(&[(tooth, -5.9 - gape * 0.4), (tooth + 1.0, -5.9 - gape * 0.5), (tooth + 0.5, -4.4 - gape * 0.4)], WHITE);
        }
        p.outlined((0.5, -8.0), 2.4, 2.4, hide);
        eye(&mut p, (1.0, -8.3), 1.1, 0.35);
    }

    /// A snapjaw gripping a vine, head down unless `rising`.
    pub(crate) fn snapjaw_climbing(&mut self, x: f32, feet: f32, rising: bool, blue: bool, t: f32) {
        let hide = if blue { BLUE } else { RED };
        let wag = (t * 0.35).sin() * 1.6;
        let mut p = self.pen(x, feet - 7.5);
        p.up = if rising { -1.0 } else { 1.0 };
        p.tube(&[(0.0, -3.0), (-wag, -5.5), (wag, -8.0)], 0.9, hide);
        for side in [-1.0, 1.0] {
            let grip = side * wag;
            p.tube(&[(side * 1.0, -2.0), (side * 3.5, -3.5 + grip), (side * 2.0, -5.0 + grip)], 0.7, hide);
            p.tube(&[(side * 1.0, 1.5), (side * 3.8, 0.5 - grip), (side * 2.2, -0.8 - grip)], 0.7, hide);
        }
        p.outlined((0.0, 0.0), 2.3, 4.2, hide);
        p.oval((0.0, 0.0), 1.0, 3.0, YELLOW);
        p.outlined((0.0, 5.0), 2.8, 2.4, hide);
        p.poly(&[(-2.2, 6.0), (2.2, 6.0), (0.0, 9.0)], hide);
        for side in [-1.0, 1.0] {
            eye(&mut p, (side * 1.5, 4.4), 0.95, 0.0);
            p.poly(&[(side * 0.4, 6.6), (side * 1.6, 6.6), (side * 1.0, 8.0)], WHITE);
        }
    }

    /// A nitpicker in flight.
    pub(crate) fn bird(&mut self, x: f32, feet: f32, dir: f32, t: f32) {
        let flap = (t * 0.45).sin();
        let mut p = self.pen(x, feet - 5.0);
        p.dir = dir;
        p.poly(&[(-3.0, -0.5), (-8.0, -1.5), (-6.5, 0.8), (-8.0, 3.0), (-3.0, 1.5)], YELLOW);
        p.outlined((-0.5, 0.5), 4.2, 2.7, PURPLE);
        p.outlined((3.0, -1.2), 2.8, 2.6, PURPLE);
        p.poly(&[(5.0, -1.4), (8.4, 0.0), (5.0, 1.0)], YELLOW);
        eye(&mut p, (3.6, -1.8), 1.0, 0.35);
        let tip = (-3.5, -1.0 - 5.5 * flap);
        p.poly(&[(-2.8, -0.2), (1.8, 0.2), (tip.0 + 1.5, tip.1)], RIM);
        p.poly(&[(-2.2, 0.0), (1.2, 0.3), (tip.0 + 1.4, tip.1 + 0.7)], LILAC);
    }

    /// A hideout spark: a glowing core with turning rays.
    pub(crate) fn spark(&mut self, x: f32, y: f32, red: bool, t: f32) {
        let (outer, inner, r) = if red { (RED, YELLOW, 4.2) } else { (BLUE, CYAN, 2.8) };
        let mut p = self.pen(x, y);
        for i in 0..8 {
            let angle = t * 0.12 + i as f32 * std::f32::consts::FRAC_PI_4;
            let long = r * if (i + (t as usize / 4)) % 2 == 0 { 1.55 } else { 1.15 };
            p.line((0.0, 0.0), (angle.cos() * long, angle.sin() * long), 0.45, inner);
        }
        p.oval((0.0, 0.0), r, r, outer);
        p.oval((0.0, 0.0), r * 0.7, r * 0.7, inner);
        p.oval((0.0, 0.0), r * 0.35, r * 0.35, WHITE);
    }

    pub(crate) fn egg(&mut self, x: f32, feet: f32) {
        let mut p = self.pen(x, feet - 3.2);
        p.outlined((0.0, 0.0), 2.4, 3.0, WHITE);
        p.oval((-0.8, -1.0), 0.6, 0.9, PINK);
    }

    /// Cherries, bananas or an apple, centred on (`x`, `y`).
    pub(crate) fn fruit(&mut self, x: f32, y: f32, kind: u8) {
        let mut p = self.pen(x, y);
        match kind {
            0 => {
                for side in [-1.0, 1.0] {
                    p.line((0.0, -5.5), (side * 2.8, 1.0), 0.45, GREEN);
                    p.outlined((side * 2.8, 2.5), 2.7, 2.7, RED);
                    p.oval((side * 2.8 - 1.0, 1.5), 0.7, 0.7, WHITE);
                }
            }
            1 => {
                for (lean, c) in [(-3.0, ORANGE), (0.0, YELLOW), (3.0, YELLOW)] {
                    p.tube(&[(0.0, -4.0), (lean * 1.2, -0.5), (lean * 1.4 + 0.8, 4.0)], 1.2, c);
                }
                p.tube(&[(0.0, -5.5), (0.0, -3.8)], 0.7, GREEN);
            }
            _ => {
                for side in [-1.0, 1.0] {
                    p.outlined((side * 1.7, 1.0), 3.3, 4.2, RED);
                }
                p.oval((0.0, 1.0), 3.0, 4.0, RED);
                p.oval((-2.6, -1.0), 0.8, 1.3, WHITE);
                p.line((0.0, -2.5), (0.6, -5.5), 0.5, HIDE);
                p.tube(&[(1.0, -4.6), (3.2, -5.4)], 0.7, GREEN);
            }
        }
    }

    /// A key on its shield.
    pub(crate) fn key_shield(&mut self, x: f32, y: f32, pink: bool) {
        let field = if pink { MAGENTA } else { BLUE };
        let mut p = self.pen(x, y - 0.5);
        let shield = |w: f32, h: f32| [(-w, -h), (w, -h), (w, h * 0.45), (0.0, h), (-w, h * 0.45)];
        p.poly(&shield(6.0, 7.0), field);
        p.poly(&shield(4.9, 6.0), YELLOW);
        p.poly(&shield(3.8, 4.8), field);
        p.oval((0.0, -2.0), 2.0, 2.0, WHITE);
        p.oval((0.0, -2.0), 0.8, 0.8, field);
        p.line((0.0, -0.5), (0.0, 3.2), 0.6, WHITE);
        p.line((0.0, 1.6), (1.5, 1.6), 0.45, WHITE);
        p.line((0.0, 3.1), (1.5, 3.1), 0.45, WHITE);
    }

    /// A chain padlock, turned green once its key is home.
    pub(crate) fn padlock(&mut self, x: f32, y: f32, open: bool) {
        let body = if open { GREEN } else { ORANGE };
        let mut p = self.pen(x, y);
        // Shackle: an open loop above the body.
        p.tube(&[(-2.5, 0.0), (-2.5, -3.5), (-1.2, -5.3), (1.2, -5.3), (2.5, -3.5), (2.5, 0.0)], 0.8, body);
        p.outlined((0.0, 1.8), 4.4, 3.8, body);
        p.oval((0.0, 0.3), 1.4, 1.4, RIM);
        p.poly(&[(-0.6, 0.8), (0.6, 0.8), (1.0, 4.0), (-1.0, 4.0)], RIM);
    }

    pub(crate) fn post_cap(&mut self, x: f32, top: f32) {
        let mut p = self.pen(x - 0.5, top);
        p.outlined((0.0, 1.8), 3.0, 1.8, BLUE);
        p.oval((-0.8, 1.1), 1.2, 0.6, CYAN);
    }

    pub(crate) fn pulley(&mut self, x: f32, y: f32) {
        let mut p = self.pen(x, y);
        for side in [-1.0, 1.0] {
            p.line((side * 6.0, -6.0), (0.0, 0.0), 0.8, RED);
        }
        p.outlined((0.0, 0.0), 5.0, 5.0, BLUE);
        p.oval((0.0, 0.0), 3.3, 3.3, PINK);
        p.oval((0.0, 0.0), 2.2, 2.2, RED);
        p.oval((0.0, 0.0), 0.9, 0.9, WHITE);
    }

    /// The springboard with its base on `feet`, squashed just after a bounce.
    pub(crate) fn springboard(&mut self, x: f32, feet: f32, squashed: bool) {
        let height = if squashed { 5.0 } else { 11.0 };
        let mut p = self.pen(x, feet);
        let coil: Vec<(f32, f32)> = (0..=6)
            .map(|i| (if i % 2 == 0 { -4.0 } else { 4.0 }, -1.0 - (height - 2.0) * i as f32 / 6.0))
            .collect();
        p.tube(&coil, 0.6, WHITE);
        for y in [-height, -0.8] {
            p.tube(&[(-7.0, y), (7.0, y)], 0.9, MAGENTA);
        }
    }
}
