#![allow(dead_code, unused_imports, clippy::all)]
//! Embedded 3D & 2D color-vector wireframe models, double-outline 3D title logo,
//! vector stroke font, HUD icons, and musical note tables for Star Wars.
//!
//! Zero external ROM or asset files are read at build time or runtime.

use std::f32::consts::TAU;

// Amplifone RGB color palette
pub const COL_RED: [u8; 3] = [255, 52, 52];
pub const COL_GREEN: [u8; 3] = [52, 255, 102];
pub const COL_YELLOW: [u8; 3] = [255, 236, 48];
pub const COL_CYAN: [u8; 3] = [56, 238, 255];
pub const COL_BLUE: [u8; 3] = [78, 148, 255];
pub const COL_MAGENTA: [u8; 3] = [255, 76, 236];
pub const COL_ORANGE: [u8; 3] = [255, 148, 36];
pub const COL_WHITE: [u8; 3] = [245, 250, 255];
pub const COL_SILVER: [u8; 3] = [170, 210, 245];

/// A 3D colored wireframe line segment in local model coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge3D {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub color: [u8; 3],
    pub intensity: u8,
}

impl Edge3D {
    pub const fn new(a: [f32; 3], b: [f32; 3], color: [u8; 3], intensity: u8) -> Self {
        Self {
            a,
            b,
            color,
            intensity,
        }
    }
}

/// 2D relative vector segment (+X = Right, +Y = Up) used for vector font glyphs and HUD icons.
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

/// Floating-point 2D segment used by the bold double-stroke 3D perspective title logo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogoSeg {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl LogoSeg {
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }
}

// -----------------------------------------------------------------------------
// 3D Wireframe Models
// -----------------------------------------------------------------------------

/// Standard Imperial TIE Fighter 3D wireframe:
/// central ball cockpit + viewport spokes + twin pylons + left/right hexagonal solar panels.
pub fn tie_fighter_edges() -> Vec<Edge3D> {
    let mut e = Vec::with_capacity(64);

    // Central octagonal cockpit pod (equator ring in XY plane + front viewport ring + rear ring)
    let pod_r = 6.2_f32;
    let front_r = 4.4_f32;
    let inner_r = 2.0_f32;
    for i in 0..8 {
        let a0 = (i as f32 / 8.0) * TAU;
        let a1 = ((i + 1) as f32 / 8.0) * TAU;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());

        // Equator hull ring
        e.push(Edge3D::new(
            [c0 * pod_r, s0 * pod_r, 0.0],
            [c1 * pod_r, s1 * pod_r, 0.0],
            COL_SILVER,
            13,
        ));
        // Forward viewport outer ring (z = +4.8)
        e.push(Edge3D::new(
            [c0 * front_r, s0 * front_r, 4.8],
            [c1 * front_r, s1 * front_r, 4.8],
            COL_CYAN,
            14,
        ));
        // Forward viewport inner hub (z = +5.6)
        e.push(Edge3D::new(
            [c0 * inner_r, s0 * inner_r, 5.6],
            [c1 * inner_r, s1 * inner_r, 5.6],
            COL_WHITE,
            15,
        ));
        // Viewport radial spokes & hull ribs
        e.push(Edge3D::new(
            [c0 * inner_r, s0 * inner_r, 5.6],
            [c0 * front_r, s0 * front_r, 4.8],
            COL_CYAN,
            13,
        ));
        if i % 2 == 0 {
            e.push(Edge3D::new(
                [c0 * front_r, s0 * front_r, 4.8],
                [c0 * pod_r, s0 * pod_r, 0.0],
                COL_SILVER,
                12,
            ));
            e.push(Edge3D::new(
                [c0 * pod_r, s0 * pod_r, 0.0],
                [c0 * 3.8, s0 * 3.8, -4.8],
                COL_SILVER,
                11,
            ));
        }
    }

    // Twin chin laser ports
    e.push(Edge3D::new([-1.8, -3.6, 5.2], [-1.8, -3.6, 7.2], COL_GREEN, 15));
    e.push(Edge3D::new([1.8, -3.6, 5.2], [1.8, -3.6, 7.2], COL_GREEN, 15));

    // Left and right wing pylons + hexagonal solar array panels
    for &side in &[-1.0_f32, 1.0_f32] {
        let px0 = side * pod_r;
        let wx = side * 18.5;
        // Pylon struts
        e.push(Edge3D::new([px0, 1.8, 1.6], [wx, 0.0, 0.0], COL_SILVER, 13));
        e.push(Edge3D::new([px0, -1.8, 1.6], [wx, 0.0, 0.0], COL_SILVER, 13));
        e.push(Edge3D::new([px0, 0.0, -2.2], [wx, 0.0, 0.0], COL_SILVER, 12));

        // Hexagonal wing panel in YZ plane at x = wx
        let hex: [[f32; 3]; 6] = [
            [wx, 22.0, 7.5],
            [wx, 22.0, -7.5],
            [wx, 0.0, -15.5],
            [wx, -22.0, -7.5],
            [wx, -22.0, 7.5],
            [wx, 0.0, 15.5],
        ];
        for i in 0..6 {
            let p0 = hex[i];
            let p1 = hex[(i + 1) % 6];
            e.push(Edge3D::new(p0, p1, COL_BLUE, 15));
            e.push(Edge3D::new([wx, 0.0, 0.0], p0, COL_CYAN, 12));
        }
    }

    e
}

/// Darth Vader's TIE Advanced x1 3D wireframe:
/// Armored central pod + extended aft hyperdrive hull + iconic bent-inward solar wings.
pub fn vader_tie_advanced_edges() -> Vec<Edge3D> {
    let mut e = Vec::with_capacity(72);

    let pod_r = 6.8_f32;
    let front_r = 4.8_f32;
    for i in 0..8 {
        let a0 = (i as f32 / 8.0) * TAU;
        let a1 = ((i + 1) as f32 / 8.0) * TAU;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());

        e.push(Edge3D::new(
            [c0 * pod_r, s0 * pod_r, 0.0],
            [c1 * pod_r, s1 * pod_r, 0.0],
            COL_MAGENTA,
            14,
        ));
        e.push(Edge3D::new(
            [c0 * front_r, s0 * front_r, 5.5],
            [c1 * front_r, s1 * front_r, 5.5],
            COL_WHITE,
            15,
        ));
        if i % 2 == 0 {
            e.push(Edge3D::new(
                [0.0, 0.0, 6.4],
                [c0 * front_r, s0 * front_r, 5.5],
                COL_RED,
                14,
            ));
            e.push(Edge3D::new(
                [c0 * front_r, s0 * front_r, 5.5],
                [c0 * pod_r, s0 * pod_r, 0.0],
                COL_CYAN,
                13,
            ));
            // Extended hyperdrive aft deck
            e.push(Edge3D::new(
                [c0 * pod_r, s0 * pod_r, 0.0],
                [c0 * 5.2, s0 * 5.2, -11.5],
                COL_MAGENTA,
                12,
            ));
        }
    }

    // Bent solar wings (vertical center section + inward-canting upper & lower foils)
    for &side in &[-1.0_f32, 1.0_f32] {
        let px0 = side * pod_r;
        let wx_mid = side * 19.5;
        let wx_tip = side * 11.5;

        // Heavy armored pylon
        e.push(Edge3D::new([px0, 2.5, 2.5], [wx_mid, 9.0, 4.0], COL_SILVER, 14));
        e.push(Edge3D::new([px0, -2.5, 2.5], [wx_mid, -9.0, 4.0], COL_SILVER, 14));
        e.push(Edge3D::new([px0, 2.5, -4.5], [wx_mid, 9.0, -4.0], COL_SILVER, 13));
        e.push(Edge3D::new([px0, -2.5, -4.5], [wx_mid, -9.0, -4.0], COL_SILVER, 13));

        // Center vertical wing section at wx_mid
        let m_fl = [wx_mid, -9.5, 15.0];
        let m_fu = [wx_mid, 9.5, 15.0];
        let m_bu = [wx_mid, 9.5, -16.0];
        let m_bl = [wx_mid, -9.5, -16.0];
        e.push(Edge3D::new(m_fl, m_fu, COL_CYAN, 15));
        e.push(Edge3D::new(m_fu, m_bu, COL_CYAN, 14));
        e.push(Edge3D::new(m_bu, m_bl, COL_CYAN, 15));
        e.push(Edge3D::new(m_bl, m_fl, COL_CYAN, 14));
        e.push(Edge3D::new(m_fl, m_bu, COL_MAGENTA, 12));
        e.push(Edge3D::new(m_fu, m_bl, COL_MAGENTA, 12));

        // Upper bent wing foil
        let t_f = [wx_tip, 21.5, 9.5];
        let t_b = [wx_tip, 21.5, -11.0];
        e.push(Edge3D::new(m_fu, t_f, COL_CYAN, 15));
        e.push(Edge3D::new(t_f, t_b, COL_WHITE, 15));
        e.push(Edge3D::new(t_b, m_bu, COL_CYAN, 15));
        e.push(Edge3D::new([wx_mid, 9.5, 0.0], [wx_tip, 21.5, -0.5], COL_MAGENTA, 13));

        // Lower bent wing foil
        let b_f = [wx_tip, -21.5, 9.5];
        let b_b = [wx_tip, -21.5, -11.0];
        e.push(Edge3D::new(m_fl, b_f, COL_CYAN, 15));
        e.push(Edge3D::new(b_f, b_b, COL_WHITE, 15));
        e.push(Edge3D::new(b_b, m_bl, COL_CYAN, 15));
        e.push(Edge3D::new([wx_mid, -9.5, 0.0], [wx_tip, -21.5, -0.5], COL_MAGENTA, 13));
    }

    e
}

/// Imperial Star Destroyer 3D wedge wireframe for space backdrop.
pub fn star_destroyer_edges() -> Vec<Edge3D> {
    let nose = [0.0, 0.0, 44.0];
    let port = [-24.0, 0.0, -30.0];
    let stbd = [24.0, 0.0, -30.0];
    let dorsal = [0.0, 6.5, -24.0];
    let keel = [0.0, -4.5, -22.0];
    let stern_top = [0.0, 3.5, -34.0];

    let mut e = vec![
        // Main dagger hull
        Edge3D::new(nose, port, COL_SILVER, 14),
        Edge3D::new(nose, stbd, COL_SILVER, 14),
        Edge3D::new(port, stbd, COL_SILVER, 13),
        Edge3D::new(nose, dorsal, COL_WHITE, 14),
        Edge3D::new(dorsal, port, COL_CYAN, 12),
        Edge3D::new(dorsal, stbd, COL_CYAN, 12),
        Edge3D::new(nose, keel, COL_BLUE, 11),
        Edge3D::new(keel, port, COL_BLUE, 11),
        Edge3D::new(keel, stbd, COL_BLUE, 11),
        Edge3D::new(dorsal, stern_top, COL_SILVER, 12),
        Edge3D::new(port, stern_top, COL_BLUE, 11),
        Edge3D::new(stbd, stern_top, COL_BLUE, 11),
    ];

    // Superstructure terrace & T-bridge tower
    let deck = [
        [-8.5, 5.5, -8.0],
        [8.5, 5.5, -8.0],
        [10.5, 6.2, -25.0],
        [-10.5, 6.2, -25.0],
    ];
    for i in 0..4 {
        e.push(Edge3D::new(deck[i], deck[(i + 1) % 4], COL_CYAN, 13));
    }
    // Bridge neck + crossbar + twin shield domes
    e.push(Edge3D::new([-2.0, 6.2, -21.0], [-2.0, 11.5, -22.5], COL_SILVER, 13));
    e.push(Edge3D::new([2.0, 6.2, -21.0], [2.0, 11.5, -22.5], COL_SILVER, 13));
    e.push(Edge3D::new([-6.5, 11.5, -22.5], [6.5, 11.5, -22.5], COL_WHITE, 15));
    e.push(Edge3D::new([-6.5, 13.5, -22.5], [6.5, 13.5, -22.5], COL_WHITE, 15));
    e.push(Edge3D::new([-6.5, 11.5, -22.5], [-6.5, 13.5, -22.5], COL_WHITE, 14));
    e.push(Edge3D::new([6.5, 11.5, -22.5], [6.5, 13.5, -22.5], COL_WHITE, 14));
    e.push(Edge3D::new([-4.2, 13.5, -22.5], [-4.2, 15.4, -22.5], COL_YELLOW, 15));
    e.push(Edge3D::new([4.2, 13.5, -22.5], [4.2, 15.4, -22.5], COL_YELLOW, 15));

    e
}

/// Unit-radius (`r = 1.0`) 3D wireframe Death Star with latitude/longitude grid,
/// equatorial trench band, and concave northern superlaser dish.
pub fn death_star_unit_edges() -> Vec<Edge3D> {
    let mut e = Vec::with_capacity(220);
    let segs = 20usize;

    // Latitude bands
    let lats: &[f32] = &[-0.78, -0.52, -0.26, 0.26, 0.52, 0.78];
    for &lat in lats {
        let y = lat.sin();
        let r = lat.cos();
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * TAU;
            e.push(Edge3D::new(
                [a0.cos() * r, y, a0.sin() * r],
                [a1.cos() * r, y, a1.sin() * r],
                COL_GREEN,
                10,
            ));
        }
    }

    // Highlighted equatorial trench double-band
    for &ty in &[-0.045_f32, 0.045_f32] {
        let r = (1.0 - ty * ty).sqrt();
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * TAU;
            e.push(Edge3D::new(
                [a0.cos() * r, ty, a0.sin() * r],
                [a1.cos() * r, ty, a1.sin() * r],
                COL_CYAN,
                14,
            ));
        }
    }

    // Longitude meridians
    let meridians = 10usize;
    let lat_steps = 12usize;
    for m in 0..meridians {
        let phi = (m as f32 / meridians as f32) * TAU;
        let (cp, sp) = (phi.cos(), phi.sin());
        for s in 0..lat_steps {
            let t0 = -std::f32::consts::FRAC_PI_2 + (s as f32 / lat_steps as f32) * std::f32::consts::PI;
            let t1 = -std::f32::consts::FRAC_PI_2
                + ((s + 1) as f32 / lat_steps as f32) * std::f32::consts::PI;
            e.push(Edge3D::new(
                [t0.cos() * cp, t0.sin(), t0.cos() * sp],
                [t1.cos() * cp, t1.sin(), t1.cos() * sp],
                COL_GREEN,
                9,
            ));
        }
    }

    // Superlaser concave dish centered along direction (0.32, 0.44, 0.84) normalized
    let raw_n = [0.32_f32, 0.44_f32, 0.838_f32];
    let n_len = (raw_n[0] * raw_n[0] + raw_n[1] * raw_n[1] + raw_n[2] * raw_n[2]).sqrt();
    let n = [raw_n[0] / n_len, raw_n[1] / n_len, raw_n[2] / n_len];
    // Orthonormal tangent basis (u, v) for the dish circle
    let u_raw = [n[2], 0.0, -n[0]];
    let u_len = (u_raw[0] * u_raw[0] + u_raw[2] * u_raw[2]).sqrt();
    let u = [u_raw[0] / u_len, 0.0, u_raw[2] / u_len];
    let v = [
        n[1] * u[2] - n[2] * u[1],
        n[2] * u[0] - n[0] * u[2],
        n[0] * u[1] - n[1] * u[0],
    ];

    let dish_r = 0.30_f32;
    let rim_depth = (1.0 - dish_r * dish_r).sqrt();
    let apex = [n[0] * 0.83, n[1] * 0.83, n[2] * 0.83];
    let dish_segs = 12usize;
    for i in 0..dish_segs {
        let a0 = (i as f32 / dish_segs as f32) * TAU;
        let a1 = ((i + 1) as f32 / dish_segs as f32) * TAU;
        let p0 = [
            n[0] * rim_depth + (u[0] * a0.cos() + v[0] * a0.sin()) * dish_r,
            n[1] * rim_depth + (u[1] * a0.cos() + v[1] * a0.sin()) * dish_r,
            n[2] * rim_depth + (u[2] * a0.cos() + v[2] * a0.sin()) * dish_r,
        ];
        let p1 = [
            n[0] * rim_depth + (u[0] * a1.cos() + v[0] * a1.sin()) * dish_r,
            n[1] * rim_depth + (u[1] * a1.cos() + v[1] * a1.sin()) * dish_r,
            n[2] * rim_depth + (u[2] * a1.cos() + v[2] * a1.sin()) * dish_r,
        ];
        e.push(Edge3D::new(p0, p1, COL_YELLOW, 15));
        if i % 2 == 0 {
            e.push(Edge3D::new(p0, apex, COL_YELLOW, 14));
        }
    }

    e
}

/// Spinning 3D plasma fireball shot by TIE Fighters, Towers, Bunkers, and Trench Turrets.
pub fn fireball_edges() -> Vec<Edge3D> {
    let r = 6.2_f32;
    let inner = 2.5_f32;
    vec![
        // Outer XY diamond
        Edge3D::new([0.0, r, 0.0], [r, 0.0, 0.0], COL_YELLOW, 15),
        Edge3D::new([r, 0.0, 0.0], [0.0, -r, 0.0], COL_YELLOW, 15),
        Edge3D::new([0.0, -r, 0.0], [-r, 0.0, 0.0], COL_YELLOW, 15),
        Edge3D::new([-r, 0.0, 0.0], [0.0, r, 0.0], COL_YELLOW, 15),
        // Diagonal X-spikes
        Edge3D::new([-r * 0.85, -r * 0.85, 0.0], [r * 0.85, r * 0.85, 0.0], COL_ORANGE, 15),
        Edge3D::new([-r * 0.85, r * 0.85, 0.0], [r * 0.85, -r * 0.85, 0.0], COL_ORANGE, 15),
        // Orthogonal YZ & XZ rings
        Edge3D::new([0.0, r * 0.8, 0.0], [0.0, 0.0, r * 0.8], COL_RED, 14),
        Edge3D::new([0.0, 0.0, r * 0.8], [0.0, -r * 0.8, 0.0], COL_RED, 14),
        Edge3D::new([r * 0.8, 0.0, 0.0], [0.0, 0.0, -r * 0.8], COL_RED, 14),
        Edge3D::new([-r * 0.8, 0.0, 0.0], [0.0, 0.0, r * 0.8], COL_RED, 14),
        // White-hot core cross
        Edge3D::new([-inner, 0.0, 0.0], [inner, 0.0, 0.0], COL_WHITE, 15),
        Edge3D::new([0.0, -inner, 0.0], [0.0, inner, 0.0], COL_WHITE, 15),
    ]
}

/// Death Star Surface Laser Tower base (tapered 3D truss from y = 0..42).
pub fn laser_tower_base_edges() -> Vec<Edge3D> {
    let mut e = Vec::with_capacity(32);
    let tiers: [(f32, f32); 4] = [(0.0, 11.5), (15.0, 9.5), (30.0, 8.0), (42.0, 6.4)];

    for (ti, &(y, w)) in tiers.iter().enumerate() {
        let corners = [[-w, y, -w], [w, y, -w], [w, y, w], [-w, y, w]];
        for i in 0..4 {
            e.push(Edge3D::new(
                corners[i],
                corners[(i + 1) % 4],
                if ti == 3 { COL_ORANGE } else { COL_RED },
                13,
            ));
        }
        if ti + 1 < tiers.len() {
            let (ny, nw) = tiers[ti + 1];
            let next_c = [[-nw, ny, -nw], [nw, ny, -nw], [nw, ny, nw], [-nw, ny, nw]];
            for i in 0..4 {
                e.push(Edge3D::new(corners[i], next_c[i], COL_RED, 14));
                // Front & side diagonal truss braces
                e.push(Edge3D::new(
                    corners[i],
                    next_c[(i + 1) % 4],
                    COL_ORANGE,
                    11,
                ));
            }
        }
    }

    e
}

/// Shootable glowing top crown of a Death Star Surface Laser Tower (y = 42..58, 200 pts).
pub fn laser_tower_top_edges() -> Vec<Edge3D> {
    let y0 = 42.0;
    let y_mid = 50.0;
    let y_tip = 59.0;
    let w0 = 6.4;
    let wm = 9.2;

    let base = [[-w0, y0, -w0], [w0, y0, -w0], [w0, y0, w0], [-w0, y0, w0]];
    let mid = [[-wm, y_mid, -wm], [wm, y_mid, -wm], [wm, y_mid, wm], [-wm, y_mid, wm]];
    let apex = [0.0, y_tip, 0.0];

    let mut e = Vec::with_capacity(20);
    for i in 0..4 {
        e.push(Edge3D::new(base[i], mid[i], COL_YELLOW, 15));
        e.push(Edge3D::new(mid[i], mid[(i + 1) % 4], COL_CYAN, 15));
        e.push(Edge3D::new(mid[i], apex, COL_YELLOW, 15));
    }
    // Twin emitter spikes
    e.push(Edge3D::new([-3.0, y_mid, wm], [-3.0, y_mid + 3.0, wm + 4.5], COL_WHITE, 15));
    e.push(Edge3D::new([3.0, y_mid, wm], [3.0, y_mid + 3.0, wm + 4.5], COL_WHITE, 15));
    e
}

/// Low armored surface bunker / pillbox turret (100 pts).
pub fn surface_bunker_edges() -> Vec<Edge3D> {
    let b = [[-11.0, 0.0, -9.0], [11.0, 0.0, -9.0], [11.0, 0.0, 9.0], [-11.0, 0.0, 9.0]];
    let t = [[-7.0, 12.0, -6.0], [7.0, 12.0, -6.0], [7.0, 12.0, 6.0], [-7.0, 12.0, 6.0]];
    let mut e = Vec::with_capacity(16);
    for i in 0..4 {
        e.push(Edge3D::new(b[i], b[(i + 1) % 4], COL_MAGENTA, 12));
        e.push(Edge3D::new(t[i], t[(i + 1) % 4], COL_ORANGE, 14));
        e.push(Edge3D::new(b[i], t[i], COL_ORANGE, 13));
    }
    // Twin gun barrels
    e.push(Edge3D::new([-3.0, 9.0, 6.0], [-3.0, 10.5, 14.0], COL_YELLOW, 15));
    e.push(Edge3D::new([3.0, 9.0, 6.0], [3.0, 10.5, 14.0], COL_YELLOW, 15));
    e
}

/// Trench floor/wall gun turret (100 pts).
pub fn trench_turret_edges() -> Vec<Edge3D> {
    let b = [[-7.5, 0.0, -7.5], [7.5, 0.0, -7.5], [7.5, 0.0, 7.5], [-7.5, 0.0, 7.5]];
    let t = [[-4.8, 10.5, -4.8], [4.8, 10.5, -4.8], [4.8, 10.5, 4.8], [-4.8, 10.5, 4.8]];
    let mut e = Vec::with_capacity(16);
    for i in 0..4 {
        e.push(Edge3D::new(b[i], b[(i + 1) % 4], COL_RED, 13));
        e.push(Edge3D::new(t[i], t[(i + 1) % 4], COL_ORANGE, 15));
        e.push(Edge3D::new(b[i], t[i], COL_RED, 14));
    }
    e.push(Edge3D::new([-2.2, 8.5, 4.8], [-2.2, 11.0, 13.5], COL_YELLOW, 15));
    e.push(Edge3D::new([2.2, 8.5, 4.8], [2.2, 11.0, 13.5], COL_YELLOW, 15));
    e
}

/// Glowing 3D box girder beam `[x0..x1] x [y0..y1] x [-dz..+dz]` for Trench Catwalk barriers.
pub fn build_catwalk_beam_edges(x0: f32, x1: f32, y0: f32, y1: f32, dz: f32, col: [u8; 3]) -> Vec<Edge3D> {
    let f = [[x0, y0, dz], [x1, y0, dz], [x1, y1, dz], [x0, y1, dz]];
    let b = [[x0, y0, -dz], [x1, y0, -dz], [x1, y1, -dz], [x0, y1, -dz]];
    let mut e = Vec::with_capacity(18);
    for i in 0..4 {
        e.push(Edge3D::new(f[i], f[(i + 1) % 4], col, 15));
        e.push(Edge3D::new(b[i], b[(i + 1) % 4], col, 13));
        e.push(Edge3D::new(f[i], b[i], COL_WHITE, 14));
    }
    // Internal X-truss girders across front face so the barrier stands out unmistakably
    let spans = 3;
    for s in 0..spans {
        let sx0 = x0 + (x1 - x0) * (s as f32 / spans as f32);
        let sx1 = x0 + (x1 - x0) * ((s + 1) as f32 / spans as f32);
        e.push(Edge3D::new([sx0, y0, dz], [sx1, y1, dz], COL_YELLOW, 14));
        e.push(Edge3D::new([sx0, y1, dz], [sx1, y0, dz], COL_YELLOW, 14));
    }
    e
}

/// Thermal Exhaust Port 3D target housing set into the trench floor/end wall.
pub fn exhaust_port_edges() -> Vec<Edge3D> {
    let mut e = Vec::with_capacity(40);
    let r_outer = 16.5_f32;
    let r_inner = 9.5_f32;
    let r_deep = 6.0_f32;

    for i in 0..8 {
        let a0 = (i as f32 / 8.0) * TAU;
        let a1 = ((i + 1) as f32 / 8.0) * TAU;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());

        // Outer glowing target ring
        e.push(Edge3D::new(
            [c0 * r_outer, s0 * r_outer, 2.0],
            [c1 * r_outer, s1 * r_outer, 2.0],
            COL_YELLOW,
            15,
        ));
        // Inner exhaust port lip
        e.push(Edge3D::new(
            [c0 * r_inner, s0 * r_inner, 0.0],
            [c1 * r_inner, s1 * r_inner, 0.0],
            COL_CYAN,
            15,
        ));
        // Deep thermal shaft ring
        e.push(Edge3D::new(
            [c0 * r_deep, s0 * r_deep, -18.0],
            [c1 * r_deep, s1 * r_deep, -18.0],
            COL_WHITE,
            15,
        ));
        // Radial shaft walls
        e.push(Edge3D::new(
            [c0 * r_outer, s0 * r_outer, 2.0],
            [c0 * r_inner, s0 * r_inner, 0.0],
            COL_YELLOW,
            14,
        ));
        e.push(Edge3D::new(
            [c0 * r_inner, s0 * r_inner, 0.0],
            [c0 * r_deep, s0 * r_deep, -18.0],
            COL_CYAN,
            14,
        ));
    }
    e
}

// -----------------------------------------------------------------------------
// Bold Double-Stroke 3D Perspective "STAR WARS" Vector Logo
// (Zero company name, zero copyright symbol, zero year!)
// -----------------------------------------------------------------------------

fn add_box_outline(out: &mut Vec<LogoSeg>, pts: &[(f32, f32)], closed: bool) {
    for w in pts.windows(2) {
        out.push(LogoSeg::new(w[0].0, w[0].1, w[1].0, w[1].1));
    }
    if closed && pts.len() >= 3 {
        let last = pts[pts.len() - 1];
        let first = pts[0];
        out.push(LogoSeg::new(last.0, last.1, first.0, first.1));
    }
}

/// Builds the iconic stacked bold double-outline `"STAR"` / `"WARS"` 3D vector logo
/// in centered local XY coordinates (`x in [-92..92]`, `y in [-38..38]`, +Y = Up).
pub fn star_wars_logo_segs() -> Vec<LogoSeg> {
    let mut s = Vec::with_capacity(140);

    // Helper: adds a bold double-lined glyph at (ox, oy) with width `w` and height `h`
    // Top row: S T A R  (oy = +5.0, h = 30.0)
    // Bottom row: W A R S  (oy = -33.0, h = 30.0)
    let draw_s = |out: &mut Vec<LogoSeg>, ox: f32, oy: f32, w: f32, h: f32| {
        let t = 5.2;
        add_box_outline(
            out,
            &[
                (ox + w, oy + h),
                (ox, oy + h),
                (ox, oy + h * 0.45),
                (ox + w - t, oy + h * 0.45),
                (ox + w - t, oy + t),
                (ox, oy + t),
                (ox, oy),
                (ox + w, oy),
                (ox + w, oy + h * 0.58),
                (ox + t, oy + h * 0.58),
                (ox + t, oy + h - t),
                (ox + w, oy + h - t),
            ],
            true,
        );
    };

    let draw_t = |out: &mut Vec<LogoSeg>, ox: f32, oy: f32, w: f32, h: f32| {
        let t = 5.6;
        let mx0 = ox + (w - t) * 0.5;
        let mx1 = mx0 + t;
        add_box_outline(
            out,
            &[
                (ox, oy + h),
                (ox + w, oy + h),
                (ox + w, oy + h - t),
                (mx1, oy + h - t),
                (mx1, oy),
                (mx0, oy),
                (mx0, oy + h - t),
                (ox, oy + h - t),
            ],
            true,
        );
    };

    let draw_a = |out: &mut Vec<LogoSeg>, ox: f32, oy: f32, w: f32, h: f32| {
        let t = 5.4;
        // Outer A contour
        add_box_outline(
            out,
            &[
                (ox, oy),
                (ox + w * 0.30, oy + h),
                (ox + w * 0.70, oy + h),
                (ox + w, oy),
                (ox + w - t, oy),
                (ox + w * 0.78, oy + h * 0.28),
                (ox + w * 0.22, oy + h * 0.28),
                (ox + t, oy),
            ],
            true,
        );
        // Inner A triangle hole
        add_box_outline(
            out,
            &[
                (ox + w * 0.32, oy + h * 0.45),
                (ox + w * 0.50, oy + h - t * 0.9),
                (ox + w * 0.68, oy + h * 0.45),
            ],
            true,
        );
    };

    let draw_r = |out: &mut Vec<LogoSeg>, ox: f32, oy: f32, w: f32, h: f32| {
        let t = 5.2;
        add_box_outline(
            out,
            &[
                (ox, oy),
                (ox, oy + h),
                (ox + w * 0.82, oy + h),
                (ox + w, oy + h * 0.78),
                (ox + w, oy + h * 0.52),
                (ox + w * 0.72, oy + h * 0.42),
                (ox + w, oy),
                (ox + w - t * 1.05, oy),
                (ox + w * 0.52, oy + h * 0.40),
                (ox + t, oy + h * 0.40),
                (ox + t, oy),
            ],
            true,
        );
        // Inner R bowl window
        add_box_outline(
            out,
            &[
                (ox + t, oy + h * 0.55),
                (ox + t, oy + h - t * 0.85),
                (ox + w * 0.72, oy + h - t * 0.85),
                (ox + w - t * 0.9, oy + h * 0.72),
                (ox + w * 0.72, oy + h * 0.55),
            ],
            true,
        );
    };

    let draw_w = |out: &mut Vec<LogoSeg>, ox: f32, oy: f32, w: f32, h: f32| {
        let t = 4.8;
        add_box_outline(
            out,
            &[
                (ox, oy + h),
                (ox + t, oy + h),
                (ox + w * 0.27, oy + t * 1.2),
                (ox + w * 0.45, oy + h * 0.70),
                (ox + w * 0.55, oy + h * 0.70),
                (ox + w * 0.73, oy + t * 1.2),
                (ox + w - t, oy + h),
                (ox + w, oy + h),
                (ox + w * 0.80, oy),
                (ox + w * 0.65, oy),
                (ox + w * 0.50, oy + h * 0.46),
                (ox + w * 0.35, oy),
                (ox + w * 0.20, oy),
            ],
            true,
        );
    };

    // Top row: "STAR" with iconic framing bars extending slightly left/right
    let h = 30.0;
    draw_s(&mut s, -74.0, 5.0, 32.0, h);
    draw_t(&mut s, -37.0, 5.0, 32.0, h);
    draw_a(&mut s, 0.0, 5.0, 35.0, h);
    draw_r(&mut s, 40.0, 5.0, 34.0, h);

    // Bottom row: "WARS"
    draw_w(&mut s, -76.0, -33.0, 40.0, h);
    draw_a(&mut s, -31.0, -33.0, 35.0, h);
    draw_r(&mut s, 9.0, -33.0, 33.0, h);
    draw_s(&mut s, 47.0, -33.0, 31.0, h);

    s
}

// -----------------------------------------------------------------------------
// HUD Shield Icon & Vector Stroke Font
// -----------------------------------------------------------------------------

/// X-Wing deflector shield diamond/hexagon HUD icon (local units `[-8..8] x [-10..10]`).
pub const SHIELD_ICON_SEGS: &[VecSeg] = &[
    VecSeg::new(0, 10, 7, 5, 15),
    VecSeg::new(7, 5, 7, -4, 15),
    VecSeg::new(7, -4, 0, -10, 15),
    VecSeg::new(0, -10, -7, -4, 15),
    VecSeg::new(-7, -4, -7, 5, 15),
    VecSeg::new(-7, 5, 0, 10, 15),
    // Inner cross energy core
    VecSeg::new(0, 6, 0, -6, 13),
    VecSeg::new(-4, 1, 4, 1, 13),
];

/// Crisp arcade vector stroke font (`8x12` units, `12`-unit advance).
pub const FONT_CHAR_ADVANCE: i16 = 12;

pub const FONT_GLYPHS: [&[VecSeg]; 37] = [
    // ' '
    &[],
    // '0'
    &[
        VecSeg::new(0, 2, 2, 0, 14),
        VecSeg::new(2, 0, 6, 0, 14),
        VecSeg::new(6, 0, 8, 2, 14),
        VecSeg::new(8, 2, 8, 10, 14),
        VecSeg::new(8, 10, 6, 12, 14),
        VecSeg::new(6, 12, 2, 12, 14),
        VecSeg::new(2, 12, 0, 10, 14),
        VecSeg::new(0, 10, 0, 2, 14),
    ],
    // '1'
    &[
        VecSeg::new(2, 9, 4, 12, 14),
        VecSeg::new(4, 12, 4, 0, 14),
        VecSeg::new(1, 0, 7, 0, 14),
    ],
    // '2'
    &[
        VecSeg::new(0, 10, 2, 12, 14),
        VecSeg::new(2, 12, 6, 12, 14),
        VecSeg::new(6, 12, 8, 10, 14),
        VecSeg::new(8, 10, 8, 7, 14),
        VecSeg::new(8, 7, 0, 2, 14),
        VecSeg::new(0, 2, 0, 0, 14),
        VecSeg::new(0, 0, 8, 0, 14),
    ],
    // '3'
    &[
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(8, 12, 8, 0, 14),
        VecSeg::new(8, 0, 0, 0, 14),
        VecSeg::new(2, 6, 8, 6, 14),
    ],
    // '4'
    &[
        VecSeg::new(0, 12, 0, 6, 14),
        VecSeg::new(0, 6, 8, 6, 14),
        VecSeg::new(8, 12, 8, 0, 14),
    ],
    // '5'
    &[
        VecSeg::new(8, 12, 0, 12, 14),
        VecSeg::new(0, 12, 0, 6, 14),
        VecSeg::new(0, 6, 8, 6, 14),
        VecSeg::new(8, 6, 8, 0, 14),
        VecSeg::new(8, 0, 0, 0, 14),
    ],
    // '6'
    &[
        VecSeg::new(8, 12, 0, 12, 14),
        VecSeg::new(0, 12, 0, 0, 14),
        VecSeg::new(0, 0, 8, 0, 14),
        VecSeg::new(8, 0, 8, 6, 14),
        VecSeg::new(8, 6, 0, 6, 14),
    ],
    // '7'
    &[
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(8, 12, 3, 0, 14),
    ],
    // '8'
    &[
        VecSeg::new(0, 0, 8, 0, 14),
        VecSeg::new(8, 0, 8, 12, 14),
        VecSeg::new(8, 12, 0, 12, 14),
        VecSeg::new(0, 12, 0, 0, 14),
        VecSeg::new(0, 6, 8, 6, 14),
    ],
    // '9'
    &[
        VecSeg::new(0, 0, 8, 0, 14),
        VecSeg::new(8, 0, 8, 12, 14),
        VecSeg::new(8, 12, 0, 12, 14),
        VecSeg::new(0, 12, 0, 6, 14),
        VecSeg::new(0, 6, 8, 6, 14),
    ],
    // 'A'
    &[
        VecSeg::new(0, 0, 0, 8, 14),
        VecSeg::new(0, 8, 4, 12, 14),
        VecSeg::new(4, 12, 8, 8, 14),
        VecSeg::new(8, 8, 8, 0, 14),
        VecSeg::new(0, 5, 8, 5, 14),
    ],
    // 'B'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 6, 12, 14),
        VecSeg::new(6, 12, 8, 10, 14),
        VecSeg::new(8, 10, 8, 8, 14),
        VecSeg::new(8, 8, 6, 6, 14),
        VecSeg::new(6, 6, 0, 6, 14),
        VecSeg::new(6, 6, 8, 4, 14),
        VecSeg::new(8, 4, 8, 2, 14),
        VecSeg::new(8, 2, 6, 0, 14),
        VecSeg::new(6, 0, 0, 0, 14),
    ],
    // 'C'
    &[
        VecSeg::new(8, 12, 0, 12, 14),
        VecSeg::new(0, 12, 0, 0, 14),
        VecSeg::new(0, 0, 8, 0, 14),
    ],
    // 'D'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 5, 12, 14),
        VecSeg::new(5, 12, 8, 9, 14),
        VecSeg::new(8, 9, 8, 3, 14),
        VecSeg::new(8, 3, 5, 0, 14),
        VecSeg::new(5, 0, 0, 0, 14),
    ],
    // 'E'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(0, 6, 6, 6, 14),
        VecSeg::new(0, 0, 8, 0, 14),
    ],
    // 'F'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(0, 6, 6, 6, 14),
    ],
    // 'G'
    &[
        VecSeg::new(8, 10, 6, 12, 14),
        VecSeg::new(6, 12, 0, 12, 14),
        VecSeg::new(0, 12, 0, 0, 14),
        VecSeg::new(0, 0, 8, 0, 14),
        VecSeg::new(8, 0, 8, 5, 14),
        VecSeg::new(8, 5, 4, 5, 14),
    ],
    // 'H'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 6, 8, 6, 14),
        VecSeg::new(8, 12, 8, 0, 14),
    ],
    // 'I'
    &[
        VecSeg::new(1, 0, 7, 0, 14),
        VecSeg::new(4, 0, 4, 12, 14),
        VecSeg::new(1, 12, 7, 12, 14),
    ],
    // 'J'
    &[
        VecSeg::new(0, 3, 3, 0, 14),
        VecSeg::new(3, 0, 8, 0, 14),
        VecSeg::new(8, 0, 8, 12, 14),
    ],
    // 'K'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(8, 12, 0, 6, 14),
        VecSeg::new(0, 6, 8, 0, 14),
    ],
    // 'L'
    &[
        VecSeg::new(0, 12, 0, 0, 14),
        VecSeg::new(0, 0, 8, 0, 14),
    ],
    // 'M'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 4, 7, 14),
        VecSeg::new(4, 7, 8, 12, 14),
        VecSeg::new(8, 12, 8, 0, 14),
    ],
    // 'N'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 8, 0, 14),
        VecSeg::new(8, 0, 8, 12, 14),
    ],
    // 'O'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(8, 12, 8, 0, 14),
        VecSeg::new(8, 0, 0, 0, 14),
    ],
    // 'P'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(8, 12, 8, 6, 14),
        VecSeg::new(8, 6, 0, 6, 14),
    ],
    // 'Q'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(8, 12, 8, 3, 14),
        VecSeg::new(8, 3, 5, 0, 14),
        VecSeg::new(5, 0, 0, 0, 14),
        VecSeg::new(4, 4, 8, 0, 14),
    ],
    // 'R'
    &[
        VecSeg::new(0, 0, 0, 12, 14),
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(8, 12, 8, 6, 14),
        VecSeg::new(8, 6, 0, 6, 14),
        VecSeg::new(3, 6, 8, 0, 14),
    ],
    // 'S'
    &[
        VecSeg::new(0, 0, 8, 0, 14),
        VecSeg::new(8, 0, 8, 6, 14),
        VecSeg::new(8, 6, 0, 6, 14),
        VecSeg::new(0, 6, 0, 12, 14),
        VecSeg::new(0, 12, 8, 12, 14),
    ],
    // 'T'
    &[
        VecSeg::new(4, 0, 4, 12, 14),
        VecSeg::new(0, 12, 8, 12, 14),
    ],
    // 'U'
    &[
        VecSeg::new(0, 12, 0, 0, 14),
        VecSeg::new(0, 0, 8, 0, 14),
        VecSeg::new(8, 0, 8, 12, 14),
    ],
    // 'V'
    &[
        VecSeg::new(0, 12, 4, 0, 14),
        VecSeg::new(4, 0, 8, 12, 14),
    ],
    // 'W'
    &[
        VecSeg::new(0, 12, 0, 0, 14),
        VecSeg::new(0, 0, 4, 5, 14),
        VecSeg::new(4, 5, 8, 0, 14),
        VecSeg::new(8, 0, 8, 12, 14),
    ],
    // 'X'
    &[
        VecSeg::new(0, 0, 8, 12, 14),
        VecSeg::new(0, 12, 8, 0, 14),
    ],
    // 'Y'
    &[
        VecSeg::new(4, 0, 4, 7, 14),
        VecSeg::new(4, 7, 0, 12, 14),
        VecSeg::new(8, 12, 4, 7, 14),
    ],
    // 'Z'
    &[
        VecSeg::new(0, 12, 8, 12, 14),
        VecSeg::new(8, 12, 0, 0, 14),
        VecSeg::new(0, 0, 8, 0, 14),
    ],
];

const GLYPH_DASH: &[VecSeg] = &[VecSeg::new(1, 6, 7, 6, 14)];
const GLYPH_PLUS: &[VecSeg] = &[VecSeg::new(1, 6, 7, 6, 14), VecSeg::new(4, 3, 4, 9, 14)];
const GLYPH_DOT: &[VecSeg] = &[
    VecSeg::new(3, 0, 5, 0, 14),
    VecSeg::new(5, 0, 5, 2, 14),
    VecSeg::new(5, 2, 3, 2, 14),
    VecSeg::new(3, 2, 3, 0, 14),
];
const GLYPH_SLASH: &[VecSeg] = &[VecSeg::new(1, 0, 7, 12, 14)];
const GLYPH_COLON: &[VecSeg] = &[VecSeg::new(4, 3, 4, 5, 14), VecSeg::new(4, 8, 4, 10, 14)];
const GLYPH_BANG: &[VecSeg] = &[VecSeg::new(4, 4, 4, 12, 14), VecSeg::new(4, 0, 4, 2, 14)];
const GLYPH_LT: &[VecSeg] = &[VecSeg::new(7, 11, 1, 6, 14), VecSeg::new(1, 6, 7, 1, 14)];
const GLYPH_GT: &[VecSeg] = &[VecSeg::new(1, 11, 7, 6, 14), VecSeg::new(7, 6, 1, 1, 14)];

pub fn glyph_for_char(ch: char) -> &'static [VecSeg] {
    match ch.to_ascii_uppercase() {
        ' ' => FONT_GLYPHS[0],
        '0'..='9' => FONT_GLYPHS[1 + (ch as usize - '0' as usize)],
        'A'..='Z' => FONT_GLYPHS[11 + (ch.to_ascii_uppercase() as usize - 'A' as usize)],
        '-' => GLYPH_DASH,
        '+' => GLYPH_PLUS,
        '.' => GLYPH_DOT,
        '/' => GLYPH_SLASH,
        ':' => GLYPH_COLON,
        '!' => GLYPH_BANG,
        '<' => GLYPH_LT,
        '>' => GLYPH_GT,
        _ => FONT_GLYPHS[0],
    }
}

// -----------------------------------------------------------------------------
// Musical Fanfare Note Tables (Quad-POKEY Dual-Voice Brass Intervals)
// Each entry: (lead_freq_hz, harmony_freq_hz, duration_ms)
// -----------------------------------------------------------------------------

/// Heroic rising brass fanfare on Wave launch (B-flat major heroic interval motif).
pub const MAIN_FANFARE_NOTES: &[(f32, f32, u16)] = &[
    (233.08, 116.54, 105), // Bb3 pickup
    (233.08, 116.54, 105), // Bb3 pickup
    (233.08, 146.83, 105), // Bb3 pickup
    (466.16, 233.08, 420), // Bb4 tonic!
    (698.46, 349.23, 420), // F5 dominant fifth!
    (622.25, 311.13, 115), // Eb5 triplet
    (587.33, 293.66, 115), // D5 triplet
    (523.25, 261.63, 115), // C5 triplet
    (932.33, 466.16, 460), // Bb5 soaring octave!
    (698.46, 349.23, 240), // F5
    (622.25, 311.13, 115), // Eb5 triplet
    (587.33, 293.66, 115), // D5 triplet
    (523.25, 261.63, 115), // C5 triplet
    (932.33, 466.16, 460), // Bb5 soaring octave!
    (698.46, 349.23, 280), // F5
];

/// Noble Trench / "USE THE FORCE" horn motif (G minor rising horn theme).
pub const FORCE_MOTIF_NOTES: &[(f32, f32, u16)] = &[
    (293.66, 196.00, 210), // D4
    (392.00, 196.00, 440), // G4
    (440.00, 220.00, 240), // A4
    (466.16, 233.08, 320), // Bb4
    (523.25, 261.63, 220), // C5
    (466.16, 233.08, 480), // Bb4
    (392.00, 196.00, 520), // G4
];

/// Triumphant Rebel victory fanfare when the Death Star explodes.
pub const VICTORY_FANFARE_NOTES: &[(f32, f32, u16)] = &[
    (392.00, 196.00, 130), // G4
    (523.25, 261.63, 130), // C5
    (659.25, 329.63, 160), // E5
    (783.99, 392.00, 380), // G5
    (659.25, 329.63, 160), // E5
    (880.00, 440.00, 240), // A5
    (987.77, 493.88, 240), // B5
    (1046.50, 523.25, 620), // C6!
];

// -----------------------------------------------------------------------------
// Rebel UI Strings (Strictly zero company names, zero copyright, zero years!)
// -----------------------------------------------------------------------------

pub const STR_REBEL_PILOTS: &str = "TOP REBEL PILOTS";
pub const STR_FREE_PLAY: &str = "FREE PLAY";
pub const STR_1_COIN_1_PLAY: &str = "1 COIN 1 PLAY";
pub const STR_PRESS_START: &str = "PRESS 1P OR 2P START";
pub const STR_SELECT_WAVE: &str = "SELECT STARTING WAVE";
pub const STR_USE_THE_FORCE: &str = "USE THE FORCE";
pub const STR_GAME_OVER: &str = "THE FORCE WILL BE WITH YOU ALWAYS";
pub const STR_ENTER_INITIALS: &str = "GREAT SHOT KID - ENTER INITIALS";
