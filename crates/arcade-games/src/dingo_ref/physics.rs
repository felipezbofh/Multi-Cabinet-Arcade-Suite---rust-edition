//! Deterministic 2D AABB physics ported from Dingo Dash II.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[inline]
    pub const fn splat(v: f32) -> Self {
        Self { x: v, y: v }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Collider {
    pub half: Vec2,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsBody {
    pub grounded: bool,
    pub wall_left: bool,
    pub wall_right: bool,
    pub on_one_way: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    Ground,
    Wall,
    OneWayPlatform,
    ClimbWall,
    Road,
    Rail,
}

#[inline]
pub fn aabb_overlap(pos_a: Vec2, half_a: Vec2, pos_b: Vec2, half_b: Vec2) -> bool {
    (pos_a.x - pos_b.x).abs() < (half_a.x + half_b.x)
        && (pos_a.y - pos_b.y).abs() < (half_a.y + half_b.y)
}

pub fn resolve_solid_x(
    pos: &mut Vec2,
    vel: &mut Vec2,
    half: Vec2,
    body: &mut PhysicsBody,
    solids: &[(Vec2, Vec2, TileKind)],
) {
    body.wall_left = false;
    body.wall_right = false;
    for &(spos, shalf, kind) in solids {
        if kind == TileKind::OneWayPlatform || kind == TileKind::Road || kind == TileKind::Rail {
            continue;
        }
        if !aabb_overlap(*pos, half, spos, shalf) {
            continue;
        }
        if (pos.y - spos.y).abs() >= (half.y + shalf.y - 2.0) {
            continue;
        }
        if pos.x < spos.x {
            pos.x = spos.x - shalf.x - half.x;
            if vel.x > 0.0 {
                vel.x = 0.0;
            }
            body.wall_right = true;
        } else {
            pos.x = spos.x + shalf.x + half.x;
            if vel.x < 0.0 {
                vel.x = 0.0;
            }
            body.wall_left = true;
        }
    }
}

pub fn resolve_solid_y(
    pos: &mut Vec2,
    prev_y: f32,
    vel: &mut Vec2,
    half: Vec2,
    body: &mut PhysicsBody,
    drop_through: bool,
    solids: &[(Vec2, Vec2, TileKind)],
) {
    body.grounded = false;
    body.on_one_way = false;
    for &(spos, shalf, kind) in solids {
        if (pos.x - spos.x).abs() >= (half.x + shalf.x - 1.5) {
            continue;
        }
        if kind == TileKind::OneWayPlatform {
            if drop_through || vel.y > 0.0 {
                continue;
            }
            let top = spos.y + shalf.y;
            let prev_bottom = prev_y - half.y;
            let cur_bottom = pos.y - half.y;
            if prev_bottom >= top - 8.0 && cur_bottom <= top {
                pos.y = top + half.y;
                vel.y = 0.0;
                body.grounded = true;
                body.on_one_way = true;
            }
            continue;
        }
        if !aabb_overlap(*pos, half, spos, shalf) {
            continue;
        }
        if vel.y <= 0.0 && prev_y - half.y >= spos.y + shalf.y - 14.0 {
            pos.y = spos.y + shalf.y + half.y;
            vel.y = 0.0;
            body.grounded = true;
        } else if vel.y > 0.0 && prev_y + half.y <= spos.y - shalf.y + 14.0 {
            pos.y = spos.y - shalf.y - half.y;
            vel.y = 0.0;
        }
    }
}

/// Prevents grounded wildlife enemies from passing through solid walls, climb walls, or intact fences.
pub fn resolve_enemy_wall_bounce(
    pos: &mut Vec2,
    dir: &mut f32,
    half: Vec2,
    walls: &[(Vec2, Vec2)],
) -> bool {
    let mut bounced = false;
    for &(wpos, whalf) in walls {
        if !aabb_overlap(*pos, half, wpos, whalf) {
            continue;
        }
        if (pos.y - wpos.y).abs() >= (half.y + whalf.y - 2.0) {
            continue;
        }
        if pos.x < wpos.x {
            pos.x = wpos.x - whalf.x - half.x;
            *dir = -1.0;
        } else {
            pos.x = wpos.x + whalf.x + half.x;
            *dir = 1.0;
        }
        bounced = true;
    }
    bounced
}
