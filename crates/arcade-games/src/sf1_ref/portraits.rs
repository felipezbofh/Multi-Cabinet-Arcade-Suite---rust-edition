//! Photorealistic VS screen fighter portraits, embedded via `sprites.rs`.

use super::canvas::Canvas;

/// Smoothly blits fighter `char_id`'s photorealistic portrait into `(x, y, w, h)` in game units.
/// P1 faces right (`flip = false`), P2 mirrors to face left (`flip = true`).
pub fn draw(cv: &mut Canvas, char_id: usize, x: i32, y: i32, w: i32, h: i32, flip: bool) {
    super::sprites::draw_portrait(cv, char_id, x, y, w, h, flip);
}
