#![allow(dead_code, unused_imports, clippy::all)]
//! Authentic Atari Asteroids (1979) vector geometry and font glyphs
//! decoded from the Digital Vector Generator (DVG) ROM (035127.02).
//!
//! All coordinates are in original DVG relative units (+Y = Up, +X = Right).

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

/// Player ship wireframe pointing up (+Y) from DVG ROM $54C2.
pub const SHIP_SEGS: &[VecSeg] = &[VecSeg::new(16, -24, -16, -24, 12), VecSeg::new(-16, -24, -32, -40, 12), VecSeg::new(-32, -40, 0, 56, 12), VecSeg::new(0, 56, 32, -40, 12), VecSeg::new(32, -40, 16, -24, 12)];

/// Player ship thrust flame pointing down (-Y) from DVG ROM $54D4.
pub const THRUST_SEGS: &[VecSeg] = &[VecSeg::new(16, -24, 0, -56, 12), VecSeg::new(0, -56, -16, -24, 12)];

/// Classic flying saucer wireframe from DVG ROM $5252.
pub const SAUCER_SEGS: &[VecSeg] = &[VecSeg::new(-16, 8, 16, 8, 12), VecSeg::new(40, -8, -40, -8, 13), VecSeg::new(-40, -8, -16, -24, 13), VecSeg::new(-16, -24, 16, -24, 12), VecSeg::new(16, -24, 40, -8, 13), VecSeg::new(40, -8, 16, 8, 13), VecSeg::new(16, 8, 8, 24, 12), VecSeg::new(8, 24, -8, 24, 12), VecSeg::new(-8, 24, -16, 8, 12), VecSeg::new(-16, 8, -40, -8, 13)];

/// Copyright (C) symbol from DVG ROM $50AC.
pub const COPYRIGHT_SEGS: &[VecSeg] = &[VecSeg::new(0, 0, 6, -2, 7), VecSeg::new(6, -2, 12, 0, 7), VecSeg::new(12, 0, 12, 8, 7), VecSeg::new(12, 8, 6, 10, 7), VecSeg::new(6, 10, 0, 8, 7), VecSeg::new(0, 8, 0, 0, 7), VecSeg::new(8, 6, 4, 6, 7), VecSeg::new(4, 6, 4, 2, 7), VecSeg::new(4, 2, 8, 2, 7)];

/// Four distinct asteroid shapes decoded from DVG ROM $51E6, $51FE, $521A, $5234.
pub const ASTEROID_SHAPES: [&[VecSeg]; 4] = [
    &[VecSeg::new(0, 16, 16, 32, 7), VecSeg::new(16, 32, 32, 16, 7), VecSeg::new(32, 16, 24, 0, 7), VecSeg::new(24, 0, 32, -16, 7), VecSeg::new(32, -16, 8, -32, 8), VecSeg::new(8, -32, -16, -32, 8), VecSeg::new(-16, -32, -32, -16, 7), VecSeg::new(-32, -16, -32, 16, 7), VecSeg::new(-32, 16, -16, 32, 7), VecSeg::new(-16, 32, 0, 16, 7)],
    &[VecSeg::new(16, 8, 32, 16, 7), VecSeg::new(32, 16, 16, 32, 7), VecSeg::new(16, 32, 0, 24, 7), VecSeg::new(0, 24, -16, 32, 7), VecSeg::new(-16, 32, -32, 16, 7), VecSeg::new(-32, 16, -24, 0, 7), VecSeg::new(-24, 0, -32, -16, 7), VecSeg::new(-32, -16, -16, -32, 7), VecSeg::new(-16, -32, -8, -24, 7), VecSeg::new(-8, -24, 16, -32, 8), VecSeg::new(16, -32, 32, -8, 8), VecSeg::new(32, -8, 16, 8, 7)],
    &[VecSeg::new(-16, 0, -32, -8, 7), VecSeg::new(-32, -8, -16, -32, 7), VecSeg::new(-16, -32, 0, -8, 7), VecSeg::new(0, -8, 0, -32, 7), VecSeg::new(0, -32, 16, -32, 7), VecSeg::new(16, -32, 32, -8, 7), VecSeg::new(32, -8, 32, 8, 7), VecSeg::new(32, 8, 16, 32, 7), VecSeg::new(16, 32, -8, 32, 7), VecSeg::new(-8, 32, -32, 8, 7), VecSeg::new(-32, 8, -16, 0, 7)],
    &[VecSeg::new(8, 0, 32, 8, 7), VecSeg::new(32, 8, 32, 16, 6), VecSeg::new(32, 16, 8, 32, 7), VecSeg::new(8, 32, -16, 32, 7), VecSeg::new(-16, 32, -8, 16, 6), VecSeg::new(-8, 16, -32, 16, 7), VecSeg::new(-32, 16, -32, -8, 7), VecSeg::new(-32, -8, -16, -32, 7), VecSeg::new(-16, -32, 8, -24, 7), VecSeg::new(8, -24, 16, -32, 6), VecSeg::new(16, -32, 32, -16, 6), VecSeg::new(32, -16, 8, 0, 7)],
];

/// Four expanding shrapnel particle frames decoded from DVG ROM $51A0, $516A, $512C, $5100.
pub const SHRAPNEL_FRAMES: [[(i16, i16); 10]; 4] = [
    [(-10, 0), (-20, -10), (-10, -20), (5, -15), (15, -20), (15, -10), (20, 5), (15, 20), (-5, 15), (-20, 20)],
    [(-12, 0), (-24, -12), (-12, -24), (6, -18), (18, -24), (18, -12), (24, 6), (18, 24), (-6, 18), (-24, 24)],
    [(-14, 0), (-28, -14), (-14, -28), (7, -21), (21, -28), (21, -14), (28, 7), (21, 28), (-7, 21), (-28, 28)],
    [(-16, 0), (-32, -16), (-16, -32), (8, -24), (24, -32), (24, -16), (32, 8), (24, 32), (-8, 24), (-32, 32)],
];

/// 37-character Asteroids vector font (`' '`, `0..9`, `A..Z`), 8x12 units with 12-unit advance.
pub const FONT_CHAR_ADVANCE: i16 = 12;
pub const FONT_GLYPHS: [&[VecSeg]; 37] = [
    // ' '
    &[],
    // '0'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 0, 7), VecSeg::new(8, 0, 0, 0, 7)],
    // '1'
    &[VecSeg::new(4, 0, 4, 12, 7)],
    // '2'
    &[VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7), VecSeg::new(0, 6, 0, 0, 7), VecSeg::new(0, 0, 8, 0, 7)],
    // '3'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7), VecSeg::new(8, 12, 0, 12, 7), VecSeg::new(0, 6, 8, 6, 7)],
    // '4'
    &[VecSeg::new(0, 12, 0, 6, 7), VecSeg::new(0, 6, 8, 6, 7), VecSeg::new(8, 12, 8, 0, 7)],
    // '5'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7), VecSeg::new(0, 6, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7)],
    // '6'
    &[VecSeg::new(0, 6, 8, 6, 7), VecSeg::new(8, 6, 8, 0, 7), VecSeg::new(8, 0, 0, 0, 7), VecSeg::new(0, 0, 0, 12, 7)],
    // '7'
    &[VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 0, 7)],
    // '8'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7), VecSeg::new(8, 12, 0, 12, 7), VecSeg::new(0, 12, 0, 0, 7), VecSeg::new(0, 6, 8, 6, 7)],
    // '9'
    &[VecSeg::new(8, 0, 8, 12, 7), VecSeg::new(8, 12, 0, 12, 7), VecSeg::new(0, 12, 0, 6, 7), VecSeg::new(0, 6, 8, 6, 7)],
    // 'A'
    &[VecSeg::new(0, 0, 0, 8, 7), VecSeg::new(0, 8, 4, 12, 7), VecSeg::new(4, 12, 8, 8, 7), VecSeg::new(8, 8, 8, 0, 7), VecSeg::new(0, 4, 8, 4, 7)],
    // 'B'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 6, 12, 7), VecSeg::new(6, 12, 8, 10, 7), VecSeg::new(8, 10, 8, 8, 7), VecSeg::new(8, 8, 6, 6, 7), VecSeg::new(6, 6, 0, 6, 7), VecSeg::new(6, 6, 8, 4, 7), VecSeg::new(8, 4, 8, 2, 7), VecSeg::new(8, 2, 6, 0, 7), VecSeg::new(6, 0, 0, 0, 7)],
    // 'C'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(0, 0, 8, 0, 7)],
    // 'D'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 4, 12, 7), VecSeg::new(4, 12, 8, 8, 7), VecSeg::new(8, 8, 8, 4, 7), VecSeg::new(8, 4, 4, 0, 7), VecSeg::new(4, 0, 0, 0, 7)],
    // 'E'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(6, 6, 0, 6, 7), VecSeg::new(0, 0, 8, 0, 7)],
    // 'F'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(6, 6, 0, 6, 7)],
    // 'G'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 8, 7), VecSeg::new(4, 4, 8, 4, 7), VecSeg::new(8, 4, 8, 0, 7), VecSeg::new(8, 0, 0, 0, 7)],
    // 'H'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 6, 8, 6, 7), VecSeg::new(8, 12, 8, 0, 7)],
    // 'I'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(4, 0, 4, 12, 7), VecSeg::new(8, 12, 0, 12, 7)],
    // 'J'
    &[VecSeg::new(0, 4, 4, 0, 7), VecSeg::new(4, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7)],
    // 'K'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(6, 12, 0, 6, 7), VecSeg::new(0, 6, 6, 0, 7)],
    // 'L'
    &[VecSeg::new(0, 12, 0, 0, 7), VecSeg::new(0, 0, 8, 0, 7)],
    // 'M'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 4, 8, 7), VecSeg::new(4, 8, 8, 12, 7), VecSeg::new(8, 12, 8, 0, 7)],
    // 'N'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7)],
    // 'O'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 0, 7), VecSeg::new(8, 0, 0, 0, 7)],
    // 'P'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7)],
    // 'Q'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 4, 7), VecSeg::new(8, 4, 4, 0, 7), VecSeg::new(4, 0, 0, 0, 7), VecSeg::new(4, 4, 8, 0, 7)],
    // 'R'
    &[VecSeg::new(0, 0, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7), VecSeg::new(2, 6, 8, 0, 7)],
    // 'S'
    &[VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 6, 7), VecSeg::new(8, 6, 0, 6, 7), VecSeg::new(0, 6, 0, 12, 7), VecSeg::new(0, 12, 8, 12, 7)],
    // 'T'
    &[VecSeg::new(4, 0, 4, 12, 7), VecSeg::new(0, 12, 8, 12, 7)],
    // 'U'
    &[VecSeg::new(0, 12, 0, 0, 7), VecSeg::new(0, 0, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7)],
    // 'V'
    &[VecSeg::new(0, 12, 4, 0, 7), VecSeg::new(4, 0, 8, 12, 7)],
    // 'W'
    &[VecSeg::new(0, 12, 0, 0, 7), VecSeg::new(0, 0, 4, 4, 7), VecSeg::new(4, 4, 8, 0, 7), VecSeg::new(8, 0, 8, 12, 7)],
    // 'X'
    &[VecSeg::new(0, 0, 8, 12, 7), VecSeg::new(0, 12, 8, 0, 7)],
    // 'Y'
    &[VecSeg::new(4, 0, 4, 8, 7), VecSeg::new(4, 8, 0, 12, 7), VecSeg::new(8, 12, 4, 8, 7)],
    // 'Z'
    &[VecSeg::new(0, 12, 8, 12, 7), VecSeg::new(8, 12, 0, 0, 7), VecSeg::new(0, 0, 8, 0, 7)],
];

const GLYPH_DASH: &[VecSeg] = &[VecSeg::new(1, 6, 7, 6, 7)];
const GLYPH_DOT: &[VecSeg] = &[VecSeg::new(3, 0, 5, 0, 7), VecSeg::new(5, 0, 5, 2, 7), VecSeg::new(5, 2, 3, 2, 7), VecSeg::new(3, 2, 3, 0, 7)];
const GLYPH_SLASH: &[VecSeg] = &[VecSeg::new(1, 0, 7, 12, 7)];
const GLYPH_COLON: &[VecSeg] = &[VecSeg::new(4, 3, 4, 5, 7), VecSeg::new(4, 8, 4, 10, 7)];

/// Returns the DVG vector glyph segments for an ASCII character.
pub fn glyph_for_char(ch: char) -> &'static [VecSeg] {
    match ch.to_ascii_uppercase() {
        ' ' => FONT_GLYPHS[0],
        '0'..='9' => FONT_GLYPHS[1 + (ch as usize - '0' as usize)],
        'A'..='Z' => FONT_GLYPHS[11 + (ch.to_ascii_uppercase() as usize - 'A' as usize)],
        '-' => GLYPH_DASH,
        '.' => GLYPH_DOT,
        '/' => GLYPH_SLASH,
        ':' => GLYPH_COLON,
        _ => FONT_GLYPHS[0],
    }
}

/// Authentic English attract & prompt strings decoded from ROM $571E & $50C4.
pub const STR_HIGH_SCORES: &str = "HIGH SCORES";
pub const STR_PLAYER: &str = "PLAYER";
pub const STR_ONE_OF_TEN_BEST: &str = "YOUR SCORE IS ONE OF THE TEN BEST";
pub const STR_ENTER_INITIALS: &str = "PLEASE ENTER YOUR INITIALS";
pub const STR_PUSH_ROTATE: &str = "PUSH ROTATE TO SELECT LETTER";
pub const STR_PUSH_HYPERSPACE: &str = "PUSH HYPERSPACE WHEN LETTER IS CORRECT";
pub const STR_PUSH_START: &str = "PUSH START";
pub const STR_GAME_OVER: &str = "GAME OVER";
pub const STR_1_COIN_1_PLAY: &str = "1 COIN 1 PLAY";
pub const STR_FREE_PLAY: &str = "FREE PLAY";
pub const STR_COPYRIGHT: &str = "1979 ATARI INC";
