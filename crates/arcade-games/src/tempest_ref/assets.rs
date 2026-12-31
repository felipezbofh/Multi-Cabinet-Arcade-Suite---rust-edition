#![allow(dead_code, unused_imports, clippy::all)]
//! Embedded Color-Vector Tempest geometry, 16 3D tube rim shapes, enemy wireframes,
//! shrapnel particle frames, and vector font glyphs.
//!
//! Zero external ROM dependencies at build or runtime.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VecSeg {
    pub x0: i16,
    pub y0: i16,
    pub x1: i16,
    pub y1: i16,
    pub z: u8,
}

impl VecSeg {
    pub const fn new(x0: i16, y0: i16, x1: i16, y1: i16, z: u8) -> Self {
        Self { x0, y0, x1, y1, z }
    }
}

/// Player yellow Claw (Blaster) gripping the rim (`y = 0`), pincers pointing inward (`+Y`).
pub const CLAW_SEGS: &[VecSeg] = &[
    // Outer spine behind the rim
    VecSeg::new(-18, -6, -8, -14, 15),
    VecSeg::new(-8, -14, 8, -14, 15),
    VecSeg::new(8, -14, 18, -6, 15),
    // Inner V-body notch
    VecSeg::new(-18, -6, -8, 2, 14),
    VecSeg::new(-8, 2, 0, -5, 14),
    VecSeg::new(0, -5, 8, 2, 14),
    VecSeg::new(8, 2, 18, -6, 14),
    // Left pincer claw
    VecSeg::new(-18, -6, -24, 5, 15),
    VecSeg::new(-24, 5, -13, 18, 15),
    VecSeg::new(-13, 18, -8, 2, 14),
    // Right pincer claw
    VecSeg::new(18, -6, 24, 5, 15),
    VecSeg::new(24, 5, 13, 18, 15),
    VecSeg::new(13, 18, 8, 2, 14),
];

/// Flipper (150 pts): red bowtie / crossed-wing tumbler.
pub const FLIPPER_SEGS: &[VecSeg] = &[
    VecSeg::new(-22, -10, -16, 10, 15),
    VecSeg::new(-16, 10, 0, 3, 14),
    VecSeg::new(0, 3, 16, 10, 14),
    VecSeg::new(16, 10, 22, -10, 15),
    VecSeg::new(22, -10, 7, -3, 14),
    VecSeg::new(7, -3, -7, -3, 14),
    VecSeg::new(-7, -3, -22, -10, 14),
    VecSeg::new(-16, 10, 7, -3, 13),
    VecSeg::new(16, 10, -7, -3, 13),
];

/// Tanker (100 pts): magenta heavy diamond carrier containing two Flippers.
pub const TANKER_SEGS: &[VecSeg] = &[
    // Outer diamond hull
    VecSeg::new(0, 18, 20, 0, 15),
    VecSeg::new(20, 0, 0, -18, 15),
    VecSeg::new(0, -18, -20, 0, 15),
    VecSeg::new(-20, 0, 0, 18, 15),
    // Inner core diamond
    VecSeg::new(0, 9, 10, 0, 13),
    VecSeg::new(10, 0, 0, -9, 13),
    VecSeg::new(0, -9, -10, 0, 13),
    VecSeg::new(-10, 0, 0, 9, 13),
    // Cross struts
    VecSeg::new(-14, 0, 14, 0, 12),
    VecSeg::new(0, -13, 0, 13, 12),
];

/// Spiker (50 pts): green spinning angular spiral that lays green tube spikes.
pub const SPIKER_SEGS: &[VecSeg] = &[
    VecSeg::new(0, 0, 4, 0, 15),
    VecSeg::new(4, 0, 4, 5, 15),
    VecSeg::new(4, 5, -5, 5, 15),
    VecSeg::new(-5, 5, -5, -6, 14),
    VecSeg::new(-5, -6, 8, -6, 14),
    VecSeg::new(8, -6, 8, 9, 14),
    VecSeg::new(8, 9, -11, 9, 13),
    VecSeg::new(-11, 9, -11, -12, 13),
    VecSeg::new(-11, -12, 14, -12, 13),
    VecSeg::new(14, -12, 14, 15, 13),
    VecSeg::new(14, 15, -16, 15, 12),
];

/// Pulsar (200 pts): cyan zig-zag electric oscillator that electrifies lanes.
pub const PULSAR_SEGS: &[VecSeg] = &[
    VecSeg::new(-22, 0, -15, 12, 15),
    VecSeg::new(-15, 12, -7, -10, 15),
    VecSeg::new(-7, -10, 0, 14, 15),
    VecSeg::new(0, 14, 7, -10, 15),
    VecSeg::new(7, -10, 15, 12, 15),
    VecSeg::new(15, 12, 22, 0, 15),
    VecSeg::new(-22, 0, -11, -8, 13),
    VecSeg::new(-11, -8, 0, -13, 13),
    VecSeg::new(0, -13, 11, -8, 13),
    VecSeg::new(11, -8, 22, 0, 13),
];

/// Fuseball (250 pts): multi-tendril crackling star plasma spark.
pub const FUSEBALL_SEGS: &[VecSeg] = &[
    VecSeg::new(0, 0, 7, 10, 15),
    VecSeg::new(7, 10, 3, 17, 15),
    VecSeg::new(0, 0, 12, -3, 15),
    VecSeg::new(12, -3, 18, 4, 15),
    VecSeg::new(0, 0, 6, -12, 15),
    VecSeg::new(6, -12, 11, -17, 15),
    VecSeg::new(0, 0, -8, -11, 15),
    VecSeg::new(-8, -11, -15, -14, 15),
    VecSeg::new(0, 0, -12, 5, 15),
    VecSeg::new(-12, 5, -17, 12, 15),
];

/// Player laser bolt wireframe (spinning cross-diamond).
pub const PLAYER_SHOT_SEGS: &[VecSeg] = &[
    VecSeg::new(0, 7, 7, 0, 15),
    VecSeg::new(7, 0, 0, -7, 15),
    VecSeg::new(0, -7, -7, 0, 15),
    VecSeg::new(-7, 0, 0, 7, 15),
    VecSeg::new(-4, -4, 4, 4, 14),
    VecSeg::new(-4, 4, 4, -4, 14),
];

/// Enemy plasma shot wireframe.
pub const ENEMY_SHOT_SEGS: &[VecSeg] = &[
    VecSeg::new(-6, 0, 6, 0, 15),
    VecSeg::new(0, -6, 0, 6, 15),
    VecSeg::new(-4, -4, 4, 4, 13),
    VecSeg::new(-4, 4, 4, -4, 13),
];

/// Expanding vector shrapnel particle offsets for enemy/player explosions.
pub const SHRAPNEL_FRAMES: [[(i16, i16); 10]; 4] = [
    [(-8, 2), (-16, -8), (-8, -17), (5, -13), (14, -16), (15, -7), (18, 5), (13, 17), (-5, 14), (-17, 16)],
    [(-12, 3), (-22, -11), (-11, -23), (7, -18), (19, -22), (21, -10), (24, 7), (18, 23), (-7, 19), (-23, 22)],
    [(-16, 4), (-28, -14), (-14, -29), (9, -23), (24, -28), (27, -13), (30, 9), (23, 29), (-9, 24), (-29, 28)],
    [(-20, 5), (-34, -17), (-17, -35), (11, -28), (29, -34), (33, -16), (36, 11), (28, 35), (-11, 29), (-35, 34)],
];

/// Complete definition of one of the 16 iconic Tempest 3D tube shapes.
#[derive(Clone, Copy, Debug)]
pub struct TubeShapeDef {
    pub name: &'static str,
    pub closed: bool,
    pub vertices: &'static [(f32, f32)],
    pub pit_scale: f32,
    pub pit_offset: (f32, f32),
}

impl TubeShapeDef {
    pub const fn lane_count(&self) -> usize {
        if self.closed {
            self.vertices.len()
        } else {
            self.vertices.len().saturating_sub(1)
        }
    }
}

// 1. Circle (16 vertices, closed -> 16 lanes)
pub const SHAPE_01_CIRCLE: &[(f32, f32)] = &[
    (-0.1951, 0.9808),
    (0.1951, 0.9808),
    (0.5556, 0.8315),
    (0.8315, 0.5556),
    (0.9808, 0.1951),
    (0.9808, -0.1951),
    (0.8315, -0.5556),
    (0.5556, -0.8315),
    (0.1951, -0.9808),
    (-0.1951, -0.9808),
    (-0.5556, -0.8315),
    (-0.8315, -0.5556),
    (-0.9808, -0.1951),
    (-0.9808, 0.1951),
    (-0.8315, 0.5556),
    (-0.5556, 0.8315),
];

// 2. Square (4 vertices, closed -> 4 lanes)
pub const SHAPE_02_SQUARE: &[(f32, f32)] = &[
    (-0.80, 0.80),
    (0.80, 0.80),
    (0.80, -0.80),
    (-0.80, -0.80),
];

// 3. Triangle (3 vertices, closed -> 3 lanes)
pub const SHAPE_03_TRIANGLE: &[(f32, f32)] = &[
    (-0.90, 0.72),
    (0.90, 0.72),
    (0.00, -0.88),
];

// 4. Plus (12 vertices, closed -> 12 lanes)
pub const SHAPE_04_PLUS: &[(f32, f32)] = &[
    (-0.34, 0.92),
    (0.34, 0.92),
    (0.34, 0.34),
    (0.92, 0.34),
    (0.92, -0.34),
    (0.34, -0.34),
    (0.34, -0.92),
    (-0.34, -0.92),
    (-0.34, -0.34),
    (-0.92, -0.34),
    (-0.92, 0.34),
    (-0.34, 0.34),
];

// 5. Bowtie (14 vertices, closed -> 14 lanes)
pub const SHAPE_05_BOWTIE: &[(f32, f32)] = &[
    (-0.26, 0.34),
    (0.26, 0.34),
    (0.60, 0.68),
    (0.94, 0.82),
    (0.98, 0.28),
    (0.98, -0.28),
    (0.94, -0.82),
    (0.60, -0.68),
    (0.26, -0.34),
    (-0.26, -0.34),
    (-0.60, -0.68),
    (-0.94, -0.82),
    (-0.98, -0.28),
    (-0.98, 0.28),
];

// 6. Stylized Cross (16 vertices, closed -> 16 lanes)
pub const SHAPE_06_CROSS: &[(f32, f32)] = &[
    (-0.24, 0.95),
    (0.24, 0.95),
    (0.36, 0.48),
    (0.48, 0.36),
    (0.95, 0.24),
    (0.95, -0.24),
    (0.48, -0.36),
    (0.36, -0.48),
    (0.24, -0.95),
    (-0.24, -0.95),
    (-0.36, -0.48),
    (-0.48, -0.36),
    (-0.95, -0.24),
    (-0.95, 0.24),
    (-0.48, 0.36),
    (-0.36, 0.48),
];

// 7. Clover (16 vertices, closed -> 16 lanes)
pub const SHAPE_07_CLOVER: &[(f32, f32)] = &[
    (-0.28, 0.94),
    (0.00, 0.56),
    (0.28, 0.94),
    (0.76, 0.76),
    (0.94, 0.28),
    (0.56, 0.00),
    (0.94, -0.28),
    (0.76, -0.76),
    (0.28, -0.94),
    (0.00, -0.56),
    (-0.28, -0.94),
    (-0.76, -0.76),
    (-0.94, -0.28),
    (-0.56, 0.00),
    (-0.94, 0.28),
    (-0.76, 0.76),
];

// 8. V-Web (15 vertices, open -> 14 lanes)
pub const SHAPE_08_V_WEB: &[(f32, f32)] = &[
    (-0.96, -0.56),
    (-0.82, -0.35),
    (-0.68, -0.14),
    (-0.54, 0.07),
    (-0.40, 0.28),
    (-0.26, 0.49),
    (-0.13, 0.70),
    (0.00, 0.88),
    (0.13, 0.70),
    (0.26, 0.49),
    (0.40, 0.28),
    (0.54, 0.07),
    (0.68, -0.14),
    (0.82, -0.35),
    (0.96, -0.56),
];

// 9. Steps (15 vertices, open -> 14 lanes)
pub const SHAPE_09_STEPS: &[(f32, f32)] = &[
    (-0.96, -0.45),
    (-0.70, -0.45),
    (-0.70, -0.05),
    (-0.42, -0.05),
    (-0.42, 0.35),
    (-0.16, 0.35),
    (-0.16, 0.76),
    (0.00, 0.76),
    (0.16, 0.76),
    (0.16, 0.35),
    (0.42, 0.35),
    (0.42, -0.05),
    (0.70, -0.05),
    (0.70, -0.45),
    (0.96, -0.45),
];

// 10. U-Web (15 vertices, open -> 14 lanes)
pub const SHAPE_10_U_WEB: &[(f32, f32)] = &[
    (-0.84, -0.78),
    (-0.84, -0.46),
    (-0.84, -0.14),
    (-0.80, 0.18),
    (-0.70, 0.48),
    (-0.50, 0.72),
    (-0.26, 0.86),
    (0.00, 0.90),
    (0.26, 0.86),
    (0.50, 0.72),
    (0.70, 0.48),
    (0.80, 0.18),
    (0.84, -0.14),
    (0.84, -0.46),
    (0.84, -0.78),
];

// 11. Flat (15 vertices, open -> 14 lanes)
pub const SHAPE_11_FLAT: &[(f32, f32)] = &[
    (-0.98, 0.74),
    (-0.84, 0.74),
    (-0.70, 0.74),
    (-0.56, 0.74),
    (-0.42, 0.74),
    (-0.28, 0.74),
    (-0.14, 0.74),
    (0.00, 0.74),
    (0.14, 0.74),
    (0.28, 0.74),
    (0.42, 0.74),
    (0.56, 0.74),
    (0.70, 0.74),
    (0.84, 0.74),
    (0.98, 0.74),
];

// 12. Heart (16 vertices, closed -> 16 lanes)
pub const SHAPE_12_HEART: &[(f32, f32)] = &[
    (0.00, 0.94),
    (0.28, 0.70),
    (0.56, 0.44),
    (0.82, 0.14),
    (0.94, -0.20),
    (0.88, -0.56),
    (0.62, -0.82),
    (0.28, -0.78),
    (0.00, -0.48),
    (-0.28, -0.78),
    (-0.62, -0.82),
    (-0.88, -0.56),
    (-0.94, -0.20),
    (-0.82, 0.14),
    (-0.56, 0.44),
    (-0.28, 0.70),
];

// 13. Star (16 vertices, closed -> 16 lanes)
pub const SHAPE_13_STAR: &[(f32, f32)] = &[
    (0.00, 0.98),
    (0.22, 0.52),
    (0.69, 0.69),
    (0.52, 0.22),
    (0.98, 0.00),
    (0.52, -0.22),
    (0.69, -0.69),
    (0.22, -0.52),
    (0.00, -0.98),
    (-0.22, -0.52),
    (-0.69, -0.69),
    (-0.52, -0.22),
    (-0.98, 0.00),
    (-0.52, 0.22),
    (-0.69, 0.69),
    (-0.22, 0.52),
];

// 14. W-Web (17 vertices, open -> 16 lanes)
pub const SHAPE_14_W_WEB: &[(f32, f32)] = &[
    (-0.96, -0.48),
    (-0.84, -0.14),
    (-0.72, 0.20),
    (-0.60, 0.54),
    (-0.48, 0.84),
    (-0.36, 0.54),
    (-0.24, 0.22),
    (-0.12, -0.06),
    (0.00, -0.26),
    (0.12, -0.06),
    (0.24, 0.22),
    (0.36, 0.54),
    (0.48, 0.84),
    (0.60, 0.54),
    (0.72, 0.20),
    (0.84, -0.14),
    (0.96, -0.48),
];

// 15. Fan (15 vertices, open -> 14 lanes)
pub const SHAPE_15_FAN: &[(f32, f32)] = &[
    (-0.96, 0.08),
    (-0.90, 0.30),
    (-0.80, 0.50),
    (-0.66, 0.66),
    (-0.49, 0.79),
    (-0.30, 0.88),
    (-0.10, 0.93),
    (0.00, 0.94),
    (0.10, 0.93),
    (0.30, 0.88),
    (0.49, 0.79),
    (0.66, 0.66),
    (0.80, 0.50),
    (0.90, 0.30),
    (0.96, 0.08),
];

// 16. Infinity / Figure-8 Waist (16 vertices, closed -> 16 lanes)
pub const SHAPE_16_INFINITY: &[(f32, f32)] = &[
    (0.00, 0.30),
    (0.34, 0.56),
    (0.68, 0.72),
    (0.94, 0.54),
    (0.98, 0.00),
    (0.94, -0.54),
    (0.68, -0.72),
    (0.34, -0.56),
    (0.00, -0.30),
    (-0.34, -0.56),
    (-0.68, -0.72),
    (-0.94, -0.54),
    (-0.98, 0.00),
    (-0.94, 0.54),
    (-0.68, 0.72),
    (-0.34, 0.56),
];

/// All 16 canonical Tempest tube definitions in level order (1..=16).
pub const TUBE_SHAPES: [TubeShapeDef; 16] = [
    TubeShapeDef { name: "CIRCLE", closed: true, vertices: SHAPE_01_CIRCLE, pit_scale: 0.21, pit_offset: (0.0, -0.05) },
    TubeShapeDef { name: "SQUARE", closed: true, vertices: SHAPE_02_SQUARE, pit_scale: 0.22, pit_offset: (0.0, -0.05) },
    TubeShapeDef { name: "TRIANGLE", closed: true, vertices: SHAPE_03_TRIANGLE, pit_scale: 0.22, pit_offset: (0.0, -0.03) },
    TubeShapeDef { name: "PLUS", closed: true, vertices: SHAPE_04_PLUS, pit_scale: 0.21, pit_offset: (0.0, -0.04) },
    TubeShapeDef { name: "BOWTIE", closed: true, vertices: SHAPE_05_BOWTIE, pit_scale: 0.21, pit_offset: (0.0, -0.04) },
    TubeShapeDef { name: "CROSS", closed: true, vertices: SHAPE_06_CROSS, pit_scale: 0.21, pit_offset: (0.0, -0.04) },
    TubeShapeDef { name: "CLOVER", closed: true, vertices: SHAPE_07_CLOVER, pit_scale: 0.21, pit_offset: (0.0, -0.04) },
    TubeShapeDef { name: "V-WEB", closed: false, vertices: SHAPE_08_V_WEB, pit_scale: 0.23, pit_offset: (0.0, -0.28) },
    TubeShapeDef { name: "STEPS", closed: false, vertices: SHAPE_09_STEPS, pit_scale: 0.23, pit_offset: (0.0, -0.28) },
    TubeShapeDef { name: "U-WEB", closed: false, vertices: SHAPE_10_U_WEB, pit_scale: 0.22, pit_offset: (0.0, -0.20) },
    TubeShapeDef { name: "FLAT", closed: false, vertices: SHAPE_11_FLAT, pit_scale: 0.26, pit_offset: (0.0, -0.42) },
    TubeShapeDef { name: "HEART", closed: true, vertices: SHAPE_12_HEART, pit_scale: 0.21, pit_offset: (0.0, -0.04) },
    TubeShapeDef { name: "STAR", closed: true, vertices: SHAPE_13_STAR, pit_scale: 0.21, pit_offset: (0.0, -0.04) },
    TubeShapeDef { name: "W-WEB", closed: false, vertices: SHAPE_14_W_WEB, pit_scale: 0.23, pit_offset: (0.0, -0.30) },
    TubeShapeDef { name: "FAN", closed: false, vertices: SHAPE_15_FAN, pit_scale: 0.23, pit_offset: (0.0, -0.32) },
    TubeShapeDef { name: "INFINITY", closed: true, vertices: SHAPE_16_INFINITY, pit_scale: 0.22, pit_offset: (0.0, -0.04) },
];

pub fn tube_def_for_level(level: u32) -> &'static TubeShapeDef {
    let idx = ((level.max(1) - 1) as usize) % TUBE_SHAPES.len();
    &TUBE_SHAPES[idx]
}

/// Vector font (`' '`, `0..9`, `A..Z`, punctuation), 8x12 units with 12-unit advance.
pub const FONT_CHAR_ADVANCE: i16 = 12;

pub const FONT_GLYPHS: [&[VecSeg]; 37] = [
    // ' '
    &[],
    // '0'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 0, 7), VecSeg::new(8, 0, 0, 0, 7)],
    // '1'
    &[VecSeg::new(4, 0, 4, 12, 7), VecSeg::new(2, 10, 4, 12, 7), VecSeg::new(1, 0, 7, 0, 7)],
    // '2'
    &[VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7), VecSeg::new(0, 6, 0, 0, 7), VecSeg::new(0, 0, 8, 0, 7)],
    // '3'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7), VecSeg::new(8, 12, 0, 12, 7), VecSeg::new(1, 6, 8, 6, 7)],
    // '4'
    &[VecSeg::new(0, 12, 0, 6, 7), VecSeg::new(0, 6, 8, 6, 7), VecSeg::new(8, 12, 8, 0, 7)],
    // '5'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7), VecSeg::new(0, 6, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7)],
    // '6'
    &[VecSeg::new(8, 12, 0, 12, 7), VecSeg::new(0, 6, 8, 6, 7), VecSeg::new(8, 6, 8, 0, 7), VecSeg::new(8, 0, 0, 0, 7), VecSeg::new(0, 0, 0, 12, 7)],
    // '7'
    &[VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 4, 0, 7)],
    // '8'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7), VecSeg::new(8, 12, 0, 12, 7), VecSeg::new(0, 12, 0, 0, 7), VecSeg::new(0, 6, 8, 6, 7)],
    // '9'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7), VecSeg::new(8, 12, 0, 12, 7), VecSeg::new(0, 12, 0, 6, 7), VecSeg::new(0, 6, 8, 6, 7)],
    // 'A'
    &[VecSeg::new(0, 0, 0, 8, 7), VecSeg::new(0, 8, 4, 12, 7), VecSeg::new(4, 12, 8, 8, 7), VecSeg::new(8, 8, 8, 0, 7), VecSeg::new(0, 4, 8, 4, 7)],
    // 'B'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 6, 12, 7), VecSeg::new(6, 12, 8, 10, 7), VecSeg::new(8, 10, 8, 8, 7), VecSeg::new(8, 8, 6, 6, 7), VecSeg::new(6, 6, 0, 6, 7), VecSeg::new(6, 6, 8, 4, 7), VecSeg::new(8, 4, 8, 2, 7), VecSeg::new(8, 2, 6, 0, 7), VecSeg::new(6, 0, 0, 0, 7)],
    // 'C'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(0, 0, 8, 0, 7)],
    // 'D'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 5, 12, 7), VecSeg::new(5, 12, 8, 9, 7), VecSeg::new(8, 9, 8, 3, 7), VecSeg::new(8, 3, 5, 0, 7), VecSeg::new(5, 0, 0, 0, 7)],
    // 'E'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(6, 6, 0, 6, 7), VecSeg::new(0, 0, 8, 0, 7)],
    // 'F'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(6, 6, 0, 6, 7)],
    // 'G'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 9, 7), VecSeg::new(4, 5, 8, 5, 7), VecSeg::new(8, 5, 8, 0, 7), VecSeg::new(8, 0, 0, 0, 7)],
    // 'H'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 6, 8, 6, 7), VecSeg::new(8, 12, 8, 0, 7)],
    // 'I'
    &[VecSeg::new(1, 0, 7, 0, 7), VecSeg::new(4, 0, 4, 12, 7), VecSeg::new(7, 12, 1, 12, 7)],
    // 'J'
    &[VecSeg::new(0, 4, 3, 0, 7), VecSeg::new(3, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7)],
    // 'K'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(7, 12, 0, 6, 7), VecSeg::new(0, 6, 7, 0, 7)],
    // 'L'
    &[VecSeg::new(0, 12, 0, 0, 7), VecSeg::new(0, 0, 8, 0, 7)],
    // 'M'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 4, 7, 7), VecSeg::new(4, 7, 8, 12, 7), VecSeg::new(8, 12, 8, 0, 7)],
    // 'N'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7)],
    // 'O'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 0, 7), VecSeg::new(8, 0, 0, 0, 7)],
    // 'P'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7)],
    // 'Q'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 4, 7), VecSeg::new(8, 4, 4, 0, 7), VecSeg::new(4, 0, 0, 0, 7), VecSeg::new(4, 4, 8, 0, 7)],
    // 'R'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7), VecSeg::new(3, 6, 8, 0, 7)],
    // 'S'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7), VecSeg::new(0, 6, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7)],
    // 'T'
    &[VecSeg::new(4, 0, 4, 12, 7), VecSeg::new(0, 12, 8, 12, 7)],
    // 'U'
    &[VecSeg::new(0, 12, 0, 0, 7), VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7)],
    // 'V'
    &[VecSeg::new(0, 12, 4, 0, 7), VecSeg::new(4, 0, 8, 12, 7)],
    // 'W'
    &[VecSeg::new(0, 12, 0, 0, 7), VecSeg::new(0, 0, 4, 5, 7), VecSeg::new(4, 5, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7)],
    // 'X'
    &[VecSeg::new(0, 0, 8, 12, 7), VecSeg::new(0, 12, 8, 0, 7)],
    // 'Y'
    &[VecSeg::new(4, 0, 4, 7, 7), VecSeg::new(4, 7, 0, 12, 7), VecSeg::new(8, 12, 4, 7, 7)],
    // 'Z'
    &[VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 0, 0, 7), VecSeg::new(0, 0, 8, 0, 7)],
];

const GLYPH_DASH: &[VecSeg] = &[VecSeg::new(1, 6, 7, 6, 7)];
const GLYPH_DOT: &[VecSeg] = &[
    VecSeg::new(3, 0, 5, 0, 7),
    VecSeg::new(5, 0, 5, 2, 7),
    VecSeg::new(5, 2, 3, 2, 7),
    VecSeg::new(3, 2, 3, 0, 7),
];
const GLYPH_SLASH: &[VecSeg] = &[VecSeg::new(1, 0, 7, 12, 7)];
const GLYPH_COLON: &[VecSeg] = &[VecSeg::new(4, 2, 4, 4, 7), VecSeg::new(4, 8, 4, 10, 7)];
const GLYPH_BANG: &[VecSeg] = &[VecSeg::new(4, 4, 4, 12, 7), VecSeg::new(4, 0, 4, 2, 7)];
const GLYPH_PLUS: &[VecSeg] = &[VecSeg::new(1, 6, 7, 6, 7), VecSeg::new(4, 3, 4, 9, 7)];

/// Returns the vector glyph segments for an ASCII character.
pub fn char_to_glyph(ch: char) -> &'static [VecSeg] {
    match ch.to_ascii_uppercase() {
        ' ' => FONT_GLYPHS[0],
        '0'..='9' => FONT_GLYPHS[1 + (ch as usize - '0' as usize)],
        'A'..='Z' => FONT_GLYPHS[11 + (ch.to_ascii_uppercase() as usize - 'A' as usize)],
        '-' => GLYPH_DASH,
        '.' => GLYPH_DOT,
        '/' => GLYPH_SLASH,
        ':' => GLYPH_COLON,
        '!' => GLYPH_BANG,
        '+' => GLYPH_PLUS,
        _ => FONT_GLYPHS[0],
    }
}
