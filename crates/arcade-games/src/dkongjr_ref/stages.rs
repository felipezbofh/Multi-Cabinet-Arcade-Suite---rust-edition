//! The four stage layouts, on the arcade's 8-pixel tile grid.

use super::game::{ChainKey, Fruit, MovingPlat, StageKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatStyle {
    Girder,
    Island,
    /// Walkway across the top of the chains.
    Beam,
    Pipe,
    Floor,
}

#[derive(Clone, Copy, Debug)]
pub struct Platform {
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
    pub style: PlatStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VineStyle {
    Vine,
    RopeChain,
    BlueChain,
    Pole,
    GreenRope,
}

#[derive(Clone, Copy, Debug)]
pub struct Vine {
    pub x: f32,
    pub y_top: f32,
    pub y_bot: f32,
    pub style: VineStyle,
}

pub struct Layout {
    pub platforms: Vec<Platform>,
    pub moving: Vec<MovingPlat>,
    pub vines: Vec<Vine>,
    pub fruits: Vec<Fruit>,
    pub chain_keys: Vec<ChainKey>,
    pub start: (f32, f32),
    /// Feet of Mario and the top-left of the cage.
    pub mario: (f32, f32),
    pub cage: (f32, f32),
    pub key: Option<(f32, f32)>,
    pub spring: Option<(f32, f32)>,
}

/// Platform covering tile columns `c0..=c1` with its surface at tile row `row`.
fn plat(c0: u8, c1: u8, row: u8, style: PlatStyle) -> Platform {
    Platform { x0: f32::from(c0) * 8.0, x1: f32::from(c1 + 1) * 8.0, y: f32::from(row) * 8.0, style }
}

/// Vine in tile column `col` covering tile rows `r0..=r1`.
fn vine(col: u8, r0: u8, r1: u8, style: VineStyle) -> Vine {
    Vine { x: f32::from(col) * 8.0 + 4.0, y_top: f32::from(r0) * 8.0, y_bot: f32::from(r1 + 1) * 8.0, style }
}

fn fruit(x: f32, y: f32, kind: u8) -> Fruit {
    Fruit { x, y, kind, state: 0, vy: 0.0, kills: 0 }
}

pub fn layout(kind: StageKind) -> Layout {
    use PlatStyle::*;
    use VineStyle::*;
    let base = Layout {
        platforms: Vec::new(),
        moving: Vec::new(),
        vines: Vec::new(),
        fruits: Vec::new(),
        chain_keys: Vec::new(),
        start: (16.0, 240.0),
        mario: (60.0, 72.0),
        cage: (4.0, 39.0),
        key: Some((92.0, 24.0)),
        spring: None,
    };
    match kind {
        StageKind::Vines1 => Layout {
            platforms: vec![
                plat(0, 16, 9, Girder),
                plat(16, 23, 10, Girder),
                plat(7, 9, 5, Girder),
                plat(4, 7, 15, Girder),
                plat(22, 27, 18, Girder),
                plat(4, 9, 21, Girder),
                plat(0, 6, 30, Island),
                plat(10, 13, 28, Island),
                plat(15, 17, 29, Island),
                plat(19, 22, 28, Island),
                plat(24, 27, 27, Island),
            ],
            vines: [
                (0, 10, 27), (3, 10, 26), (6, 16, 27), (11, 3, 5), (11, 10, 24), (15, 10, 18),
                (17, 3, 5), (18, 11, 24), (21, 11, 22), (24, 6, 24), (27, 6, 24),
            ]
            .iter()
            .map(|&(c, a, b)| vine(c, a, b, Vine))
            .collect(),
            fruits: vec![
                fruit(28.0, 99.0, 1),
                fruit(92.0, 99.0, 2),
                fruit(148.0, 107.0, 1),
                fruit(124.0, 163.0, 1),
                fruit(140.0, 24.0, 2),
            ],
            ..base
        },
        StageKind::Springboard2 => Layout {
            platforms: vec![
                plat(7, 9, 5, Girder),
                plat(0, 18, 9, Girder),
                plat(21, 23, 9, Girder),
                plat(0, 2, 14, Island),
                plat(24, 27, 21, Island),
                plat(0, 4, 24, Island),
                plat(20, 23, 24, Island),
                plat(0, 3, 29, Island),
                plat(9, 13, 29, Island),
                plat(22, 27, 29, Island),
            ],
            moving: vec![
                MovingPlat { x: 40.0, y: 208.0, w: 16.0, min_x: 40.0, max_x: 80.0, vx: 0.25 },
                MovingPlat { x: 136.0, y: 240.0, w: 32.0, min_x: 112.0, max_x: 176.0, vx: 0.35 },
            ],
            vines: [
                (0, 10, 12), (3, 10, 21), (6, 10, 18), (9, 10, 14), (11, 3, 5), (12, 10, 15),
                (15, 10, 14), (17, 3, 5), (18, 10, 18), (21, 10, 14), (24, 7, 14), (27, 7, 14),
                (9, 19, 22), (15, 19, 23),
            ]
            .iter()
            .map(|&(c, a, b)| vine(c, a, b, RopeChain))
            .chain([vine(24, 22, 26, GreenRope), vine(27, 22, 26, GreenRope)])
            .collect(),
            fruits: vec![
                fruit(28.0, 96.0, 1),
                fruit(76.0, 96.0, 2),
                fruit(147.0, 131.0, 1),
                fruit(140.0, 24.0, 2),
            ],
            start: (16.0, 232.0),
            spring: Some((52.0, 240.0)),
            ..base
        },
        StageKind::Chains4 => {
            let mut vines: Vec<_> = (3..=24).step_by(3).map(|c| vine(c, 11, 28, BlueChain)).collect();
            vines.push(vine(1, 11, 30, Pole));
            vines.push(vine(26, 11, 30, Pole));
            Layout {
                platforms: vec![plat(1, 26, 9, Beam), plat(0, 27, 31, Floor)],
                vines,
                fruits: vec![fruit(52.0, 164.0, 2), fruit(172.0, 164.0, 2)],
                chain_keys: [3u8, 9, 12, 15, 18, 24]
                    .iter()
                    .map(|&c| ChainKey { x: f32::from(c) * 8.0 + 4.0, y: 216.0, locked: false })
                    .collect(),
                start: (34.0, 248.0),
                mario: (40.0, 72.0),
                cage: (88.0, 30.0),
                key: None,
                ..base
            }
        }
        StageKind::Hideout3 => Layout {
            platforms: vec![
                plat(6, 9, 5, Pipe),
                plat(0, 3, 9, Pipe),
                plat(5, 22, 9, Pipe),
                plat(5, 22, 16, Pipe),
                plat(24, 27, 16, Pipe),
                plat(0, 3, 21, Pipe),
                plat(5, 22, 21, Pipe),
                plat(5, 22, 26, Pipe),
                plat(0, 6, 31, Floor),
            ],
            vines: [(0, 11, 28), (3, 11, 28), (11, 3, 5), (24, 6, 26), (27, 6, 20)]
                .iter()
                .map(|&(c, a, b)| vine(c, a, b, Pole))
                .collect(),
            fruits: vec![fruit(92.0, 107.0, 2), fruit(124.0, 147.0, 2), fruit(100.0, 187.0, 2)],
            mario: (76.0, 66.0),
            start: (16.0, 248.0),
            ..base
        },
    }
}
