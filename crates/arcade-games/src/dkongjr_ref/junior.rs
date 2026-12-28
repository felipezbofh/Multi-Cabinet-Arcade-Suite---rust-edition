//! Junior, drawn at full resolution as a jointed figure.

use super::assets::{Rgb, PEACH, RED, WHITE};
use super::game::DkongJrGame;
use super::pen::Pen;

const FUR: Rgb = [186, 82, 14];
const EDGE: Rgb = [84, 30, 0];

const EYE: Rgb = [20, 10, 10];

#[derive(Clone, Copy)]
pub enum Pose {
    Sit,
    /// The argument is the point in the stride, in radians.
    Walk(f32),
    Jump,
    /// Side view, holding a vine `reach` units ahead.
    Climb { reach: f32, phase: f32 },
    /// Facing out, a hand and a foot on each of two vines.
    Straddle { left: f32, right: f32, phase: f32 },
    /// Arms up or down.
    Dead(bool),
}

trait Body {
    fn limb(&mut self, from: (f32, f32), bend: (f32, f32), to: (f32, f32));
    fn body(&mut self, at: (f32, f32), rx: f32, ry: f32, belly: (f32, f32));
    fn head(&mut self, at: (f32, f32), turn: f32, dead: bool);
}

impl Body for Pen<'_> {
    /// A bent arm or leg ending in a hand or foot.
    fn limb(&mut self, from: (f32, f32), bend: (f32, f32), to: (f32, f32)) {
        for (r, c) in [(2.1, EDGE), (1.6, FUR)] {
            self.blob(from, bend, r, 1.0, c);
            self.blob(bend, to, r, 1.0, c);
        }
        self.outlined(to, 1.9, 1.6, PEACH);
    }

    fn body(&mut self, at: (f32, f32), rx: f32, ry: f32, belly: (f32, f32)) {
        self.outlined(at, rx, ry, FUR);
        let shirt = (at.0 + belly.0, at.1 + belly.1);
        self.oval(shirt, rx * 0.62, ry * 0.68, WHITE);
        // The initial on the singlet.
        let (x, y) = (shirt.0, shirt.1 - 0.4);
        self.blob((x + 0.6, y - 1.6), (x + 0.6, y + 1.0), 0.45, 1.0, RED);
        self.blob((x + 0.6, y + 1.0), (x - 0.7, y + 1.0), 0.45, 1.0, RED);
    }

    /// `turn` slides the face from front-on (0) towards profile.
    fn head(&mut self, at: (f32, f32), turn: f32, dead: bool) {
        let (x, y) = at;
        self.blob((x - 1.0, y - 5.0), (x + 0.5, y - 6.4), 1.0, 1.0, EDGE);
        for side in [-1.0, 1.0] {
            if turn == 0.0 || side < 0.0 {
                self.outlined((x + side * 5.4 - turn * 0.5, y), 1.7, 2.0, PEACH);
            }
        }
        self.outlined(at, 5.6, 5.2, FUR);
        let fx = x + turn;
        for side in [-1.6, 1.6] {
            self.oval((fx + side, y - 1.0), 2.0, 2.3, PEACH);
        }
        self.oval((fx, y + 2.0), 3.8, 2.8, PEACH);
        for side in [-1.5, 1.5] {
            let eye = (fx + side, y - 1.2);
            if dead {
                for slope in [-0.8, 0.8] {
                    self.blob((eye.0 - 0.8, eye.1 - slope), (eye.0 + 0.8, eye.1 + slope), 0.35, 1.0, EYE);
                }
            } else {
                self.oval(eye, 1.1, 1.5, WHITE);
                self.oval((eye.0 + turn * 0.15, eye.1 + 0.2), 0.6, 0.85, EYE);
            }
        }
        for side in [-0.7, 0.7] {
            self.oval((fx + side, y + 1.1), 0.35, 0.45, EDGE);
        }
        self.blob((fx - 1.6, y + 2.9), (fx + 1.6, y + 2.9), 0.4, 1.0, EDGE);
    }
}

impl DkongJrGame {
    pub(crate) fn junior(&mut self, x: f32, feet: f32, dir: f32, pose: Pose) {
        let mut p = self.pen(x, feet);
        p.dir = dir;
        match pose {
            Pose::Sit => {
                for s in [-1.0, 1.0] {
                    p.limb((s * 3.0, -4.0), (s * 6.5, -4.0), (s * 4.5, -1.6));
                }
                p.body((0.0, -6.5), 5.8, 5.6, (0.0, 0.6));
                for s in [-1.0, 1.0] {
                    p.limb((s * 4.2, -9.0), (s * 8.5, -6.0), (s * 8.8, -1.8));
                }
                p.head((0.0, -13.5), 0.0, false);
            }
            Pose::Walk(phase) => {
                let (step, lift) = (phase.sin(), phase.cos().max(0.0));
                let back = (-phase.cos()).max(0.0);
                p.limb((-6.0, -7.0), (-4.5 - step, -3.5), (-6.0 - 3.0 * step, -1.6 - 2.0 * back));
                p.limb((2.0, -8.0), (5.0 - step, -4.5), (4.0 - 3.0 * step, -1.6 - 2.0 * back));
                p.body((-2.5, -8.0), 7.0, 5.0, (1.0, 1.2));
                p.head((5.0, -12.0), 1.4, false);
                p.limb((-5.0, -6.0), (-3.0 + step, -2.5), (-4.0 + 3.0 * step, -1.6 - 2.0 * lift));
                p.limb((2.0, -7.0), (6.0 + step, -4.0), (6.0 + 3.0 * step, -1.6 - 2.0 * lift));
            }
            Pose::Jump => {
                p.limb((-5.0, -7.0), (-9.0, -5.0), (-10.0, -2.0));
                p.limb((2.0, -10.0), (6.0, -12.0), (10.0, -14.0));
                p.body((-2.0, -8.5), 6.6, 5.0, (1.0, 1.0));
                p.head((3.5, -13.5), 1.4, false);
                p.limb((-4.0, -6.0), (-5.0, -2.5), (-8.0, -1.6));
                p.limb((2.0, -8.0), (6.5, -7.0), (10.5, -8.5));
            }
            Pose::Climb { reach, phase } => {
                // One hand and the opposite foot rise while the other pair pulls down.
                let s = phase.sin();
                let grip = reach - 0.5;
                p.limb((-1.0, -11.0), (2.0, -14.0 + 2.0 * s), (grip, -17.0 + 4.0 * s));
                p.limb((-2.0, -5.0), (2.5, -5.5 - 2.0 * s), (grip, -3.0 - 3.0 * s));
                p.body((-1.0, -8.5), 4.6, 5.8, (1.4, 0.8));
                p.head((-0.5, -16.0), 1.6, false);
                p.limb((0.0, -10.5), (3.0, -8.0 - 2.0 * s), (grip, -10.0 - 4.0 * s));
                p.limb((-1.0, -4.5), (3.0, -2.0 + 2.0 * s), (grip, -1.6 + 1.5 * s));
            }
            Pose::Straddle { left, right, phase } => {
                let s = phase.sin();
                for (vine, side, rise) in [(left, -1.0, s), (right, 1.0, -s)] {
                    p.limb((side * 3.0, -5.0), (vine * 0.55, -6.5 + 2.0 * rise), (vine, -2.5 + 2.5 * rise));
                    p.limb((side * 3.5, -10.5), (vine * 0.7, -10.0 - 2.0 * rise), (vine, -15.0 - 4.0 * rise));
                }
                p.body((0.0, -8.0), 5.2, 5.6, (0.0, 0.6));
                p.head((s * 0.6, -15.0), 0.0, false);
            }
            Pose::Dead(up) => {
                let hand = if up { -17.0 } else { -3.0 };
                for s in [-1.0, 1.0] {
                    p.limb((s * 3.0, -4.0), (s * 6.0, -4.0), (s * 7.0, -1.6));
                    p.limb((s * 4.0, -9.0), (s * 8.0, -9.0), (s * 9.0, hand));
                }
                p.body((0.0, -6.5), 5.6, 5.4, (0.0, 0.6));
                p.head((0.0, -13.0), 0.0, true);
            }
        }
    }

    /// The spare-life marker: just the face, half size.
    pub(crate) fn junior_head(&mut self, x: f32, y: f32) {
        let mut p = self.pen(x, y);
        p.size = 0.55;
        p.head((0.0, 0.0), 0.0, false);
    }
}
