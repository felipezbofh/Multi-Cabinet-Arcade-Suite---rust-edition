#![allow(dead_code, unused_imports, clippy::all)]
//! Authentic Williams Defender (1980) 4bpp sprites and 16-color palette
//! decoded from ROMs defend.11 and defend.3.

#[derive(Clone, Copy, Debug)]
pub struct Sprite4 {
    pub w: usize,
    pub h: usize,
    pub pixels: &'static [u8],
}

/// Williams Defender 16-color hardware palette (`BBGGGRRR` decoded from ROM $F8BE + cycling slots).
pub const BASE_PALETTE: [[u8; 3]; 16] = [
    [0, 0, 0],       // 0x0: Transparent / Black
    [255, 255, 255], // 0x1: White (score popups / highlights)
    [255, 0, 0],     // 0x2: Red (0x07)
    [0, 200, 0],     // 0x3: Green (0x28)
    [255, 185, 0],   // 0x4: Yellow / Gold (0x2F)
    [55, 35, 220],   // 0x5: Blue-Violet (0x81)
    [160, 165, 200], // 0x6: Silver / Hull Blue (0xA4)
    [195, 85, 0],    // 0x7: Orange / Terrain (0x15)
    [240, 0, 240],   // 0x8: Magenta (0xC7)
    [255, 255, 255], // 0x9: Pure White (0xFF)
    [0, 235, 255],   // 0xA: Cyan (Smart Bomb / Scanner)
    [255, 110, 40],  // 0xB: Orange-Red
    [200, 60, 255],  // 0xC: Purple (Mutant / Smart Bomb tail)
    [255, 240, 80],  // 0xD: Bright Yellow (Bomber / Cockpit)
    [60, 245, 255],  // 0xE: Electric Cyan (Cockpit / Bomber)
    [255, 120, 255], // 0xF: Bright Pink (Cockpit / Score 500)
];

const SPR_SHIP_RIGHT_DATA: &[u8] = &[0, 0, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 6, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 6, 6, 6, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 8, 8, 6, 6, 6, 6, 6, 13, 14, 15, 0, 0, 0, 0, 2, 6, 8, 8, 8, 8, 6, 6, 6, 6, 6, 6, 6, 9, 3, 0, 0, 0, 8, 8, 8, 6, 9, 3, 0, 0, 0, 0, 0, 0, 0, 0];
pub const SPR_SHIP_RIGHT: Sprite4 = Sprite4 { w: 16, h: 6, pixels: SPR_SHIP_RIGHT_DATA };
const SPR_SHIP_LEFT_DATA: &[u8] = &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 6, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 6, 6, 6, 6, 3, 0, 0, 0, 0, 15, 14, 13, 6, 6, 6, 6, 6, 8, 8, 3, 0, 0, 3, 9, 6, 6, 6, 6, 6, 6, 6, 8, 8, 8, 8, 6, 3, 0, 0, 0, 0, 0, 0, 0, 0, 3, 9, 6, 8, 8, 8, 0, 0, 0];
pub const SPR_SHIP_LEFT: Sprite4 = Sprite4 { w: 16, h: 6, pixels: SPR_SHIP_LEFT_DATA };
const SPR_LIFE_ICON_DATA: &[u8] = &[0, 6, 6, 0, 0, 0, 0, 0, 0, 0, 2, 6, 6, 6, 0, 0, 0, 0, 0, 0, 6, 8, 6, 6, 6, 6, 14, 13, 0, 0, 2, 8, 8, 6, 6, 6, 6, 6, 6, 3];
pub const SPR_LIFE_ICON: Sprite4 = Sprite4 { w: 10, h: 4, pixels: SPR_LIFE_ICON_DATA };
const SPR_SMART_BOMB_DATA: &[u8] = &[9, 0, 9, 9, 9, 0, 0, 9, 9, 9, 12, 12, 9, 0, 9, 9, 9, 0];
pub const SPR_SMART_BOMB: Sprite4 = Sprite4 { w: 6, h: 3, pixels: SPR_SMART_BOMB_DATA };
const SPR_LANDER_0_DATA: &[u8] = &[0, 0, 0, 4, 4, 4, 0, 0, 0, 0, 0, 0, 3, 4, 4, 4, 3, 0, 0, 0, 0, 3, 3, 0, 3, 3, 0, 3, 0, 0, 0, 3, 3, 0, 3, 3, 0, 3, 0, 0, 0, 0, 3, 4, 3, 4, 3, 0, 0, 0, 0, 0, 3, 0, 3, 0, 3, 0, 0, 0, 0, 3, 0, 0, 3, 0, 0, 3, 0, 0, 3, 0, 0, 0, 3, 0, 0, 0, 3, 0];
pub const SPR_LANDER_0: Sprite4 = Sprite4 { w: 10, h: 8, pixels: SPR_LANDER_0_DATA };
const SPR_LANDER_1_DATA: &[u8] = &[0, 0, 0, 4, 4, 4, 0, 0, 0, 0, 0, 0, 3, 4, 4, 4, 3, 0, 0, 0, 0, 3, 0, 3, 3, 0, 3, 3, 0, 0, 0, 3, 0, 3, 3, 0, 3, 3, 0, 0, 0, 0, 3, 4, 3, 4, 3, 0, 0, 0, 0, 0, 3, 0, 3, 0, 3, 0, 0, 0, 0, 3, 0, 0, 3, 0, 0, 3, 0, 0, 3, 0, 0, 0, 3, 0, 0, 0, 3, 0];
pub const SPR_LANDER_1: Sprite4 = Sprite4 { w: 10, h: 8, pixels: SPR_LANDER_1_DATA };
const SPR_LANDER_2_DATA: &[u8] = &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 3, 3, 3, 3, 0, 0, 0, 0, 3, 3, 3, 0, 3, 3, 3, 0, 0, 0, 3, 3, 3, 0, 3, 3, 3, 0, 0, 0, 0, 3, 3, 3, 3, 3, 0, 0, 0, 0, 0, 3, 0, 3, 0, 3, 0, 0, 0, 0, 3, 0, 0, 3, 0, 0, 3, 0, 0, 3, 0, 0, 0, 3, 0, 0, 0, 3, 0];
pub const SPR_LANDER_2: Sprite4 = Sprite4 { w: 10, h: 8, pixels: SPR_LANDER_2_DATA };
const SPR_MUTANT_DATA: &[u8] = &[0, 0, 0, 12, 12, 0, 0, 0, 0, 0, 0, 0, 3, 12, 12, 0, 3, 0, 0, 0, 0, 3, 0, 12, 12, 8, 0, 3, 0, 0, 0, 3, 0, 8, 7, 8, 0, 3, 0, 0, 0, 0, 3, 8, 7, 8, 3, 0, 0, 0, 0, 0, 3, 0, 7, 0, 3, 0, 0, 0, 0, 3, 0, 0, 7, 0, 0, 3, 0, 0, 3, 0, 0, 0, 7, 0, 0, 0, 3, 0];
pub const SPR_MUTANT: Sprite4 = Sprite4 { w: 10, h: 8, pixels: SPR_MUTANT_DATA };
const SPR_BAITER_0_DATA: &[u8] = &[0, 0, 3, 3, 3, 3, 3, 3, 3, 0, 0, 0, 0, 3, 7, 0, 0, 7, 0, 0, 7, 3, 0, 0, 3, 4, 4, 0, 4, 4, 0, 4, 4, 0, 3, 0, 0, 3, 3, 3, 3, 3, 3, 3, 3, 3, 0, 0];
pub const SPR_BAITER_0: Sprite4 = Sprite4 { w: 12, h: 4, pixels: SPR_BAITER_0_DATA };
const SPR_BAITER_1_DATA: &[u8] = &[0, 0, 3, 3, 3, 3, 3, 3, 3, 0, 0, 0, 0, 3, 0, 0, 7, 0, 0, 7, 0, 3, 0, 0, 3, 0, 4, 4, 0, 4, 4, 0, 4, 4, 3, 0, 0, 3, 3, 3, 3, 3, 3, 3, 3, 3, 0, 0];
pub const SPR_BAITER_1: Sprite4 = Sprite4 { w: 12, h: 4, pixels: SPR_BAITER_1_DATA };
const SPR_BAITER_2_DATA: &[u8] = &[0, 0, 3, 3, 3, 3, 3, 3, 3, 0, 0, 0, 0, 3, 0, 7, 0, 0, 7, 0, 0, 3, 0, 0, 3, 4, 0, 4, 4, 0, 4, 4, 0, 4, 3, 0, 0, 3, 3, 3, 3, 3, 3, 3, 3, 3, 0, 0];
pub const SPR_BAITER_2: Sprite4 = Sprite4 { w: 12, h: 4, pixels: SPR_BAITER_2_DATA };
const SPR_BOMBER_0_DATA: &[u8] = &[0, 8, 8, 8, 8, 8, 0, 0, 0, 8, 8, 8, 8, 8, 0, 0, 13, 13, 13, 13, 13, 8, 0, 0, 13, 14, 14, 14, 13, 8, 0, 0, 13, 14, 15, 14, 13, 8, 0, 0, 13, 14, 14, 14, 13, 0, 0, 0, 13, 13, 13, 13, 13, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub const SPR_BOMBER_0: Sprite4 = Sprite4 { w: 8, h: 8, pixels: SPR_BOMBER_0_DATA };
const SPR_BOMBER_1_DATA: &[u8] = &[0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 8, 8, 8, 8, 0, 0, 13, 13, 13, 13, 13, 8, 0, 0, 13, 14, 14, 14, 13, 8, 0, 0, 13, 14, 15, 14, 13, 8, 0, 0, 13, 14, 14, 14, 13, 8, 0, 0, 13, 13, 13, 13, 13, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub const SPR_BOMBER_1: Sprite4 = Sprite4 { w: 8, h: 8, pixels: SPR_BOMBER_1_DATA };
const SPR_BOMBER_2_DATA: &[u8] = &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 13, 13, 13, 13, 13, 8, 0, 0, 13, 14, 14, 14, 13, 8, 0, 0, 13, 14, 15, 14, 13, 8, 0, 0, 13, 14, 14, 14, 13, 8, 0, 0, 13, 13, 13, 13, 13, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub const SPR_BOMBER_2: Sprite4 = Sprite4 { w: 8, h: 8, pixels: SPR_BOMBER_2_DATA };
const SPR_BOMBER_3_DATA: &[u8] = &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 13, 13, 13, 13, 13, 0, 0, 0, 13, 14, 14, 14, 13, 8, 0, 0, 13, 14, 15, 14, 13, 8, 0, 0, 13, 14, 14, 14, 13, 8, 0, 0, 13, 13, 13, 13, 13, 8, 0, 0, 0, 0, 8, 8, 8, 8, 0, 0];
pub const SPR_BOMBER_3: Sprite4 = Sprite4 { w: 8, h: 8, pixels: SPR_BOMBER_3_DATA };
const SPR_POD_0_DATA: &[u8] = &[0, 0, 0, 15, 0, 0, 0, 0, 0, 14, 0, 8, 0, 14, 0, 0, 0, 0, 8, 12, 8, 0, 0, 0, 13, 8, 12, 8, 12, 8, 13, 0, 0, 0, 8, 12, 8, 0, 0, 0, 0, 14, 0, 8, 0, 14, 0, 0, 0, 0, 0, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub const SPR_POD_0: Sprite4 = Sprite4 { w: 8, h: 8, pixels: SPR_POD_0_DATA };
const SPR_POD_1_DATA: &[u8] = &[0, 0, 0, 6, 6, 0, 0, 0, 0, 0, 14, 6, 6, 13, 0, 0, 0, 13, 12, 8, 8, 12, 14, 0, 6, 12, 8, 3, 2, 8, 12, 6, 6, 12, 8, 2, 2, 8, 12, 6, 0, 13, 12, 8, 8, 12, 14, 0, 0, 0, 14, 12, 6, 13, 0, 0, 0, 0, 0, 6, 6, 0, 0, 0];
pub const SPR_POD_1: Sprite4 = Sprite4 { w: 8, h: 8, pixels: SPR_POD_1_DATA };
const SPR_SWARMER_DATA: &[u8] = &[0, 0, 2, 0, 0, 0, 0, 2, 2, 2, 0, 0, 2, 3, 2, 3, 2, 0, 0, 2, 2, 2, 0, 0];
pub const SPR_SWARMER: Sprite4 = Sprite4 { w: 6, h: 4, pixels: SPR_SWARMER_DATA };
const SPR_HUMANOID_0_DATA: &[u8] = &[3, 3, 0, 0, 4, 3, 0, 0, 4, 3, 8, 0, 8, 7, 8, 0, 8, 7, 8, 0, 0, 7, 0, 0, 0, 7, 0, 0, 0, 7, 0, 0];
pub const SPR_HUMANOID_0: Sprite4 = Sprite4 { w: 4, h: 8, pixels: SPR_HUMANOID_0_DATA };
const SPR_HUMANOID_1_DATA: &[u8] = &[0, 3, 3, 0, 0, 3, 4, 0, 8, 3, 4, 0, 8, 7, 8, 0, 8, 7, 8, 0, 0, 7, 0, 0, 0, 7, 0, 0, 0, 7, 0, 0];
pub const SPR_HUMANOID_1: Sprite4 = Sprite4 { w: 4, h: 8, pixels: SPR_HUMANOID_1_DATA };
const SPR_MINE_0_DATA: &[u8] = &[10, 0, 10, 0, 0, 10, 0, 0, 10, 0, 10, 0];
pub const SPR_MINE_0: Sprite4 = Sprite4 { w: 4, h: 3, pixels: SPR_MINE_0_DATA };
const SPR_MINE_1_DATA: &[u8] = &[0, 10, 0, 0, 10, 10, 10, 0, 0, 10, 0, 0];
pub const SPR_MINE_1: Sprite4 = Sprite4 { w: 4, h: 3, pixels: SPR_MINE_1_DATA };
const SPR_SCORE_250_DATA: &[u8] = &[1, 1, 1, 0, 1, 1, 1, 0, 1, 1, 1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0, 1, 0, 1, 1, 1, 0, 1, 1, 1, 0, 1, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 1, 1, 0, 1, 1, 1, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub const SPR_SCORE_250: Sprite4 = Sprite4 { w: 12, h: 6, pixels: SPR_SCORE_250_DATA };
const SPR_SCORE_500_DATA: &[u8] = &[15, 15, 15, 0, 14, 14, 14, 0, 13, 13, 13, 0, 15, 0, 0, 0, 14, 0, 14, 0, 13, 0, 13, 0, 15, 15, 15, 0, 14, 0, 14, 0, 13, 0, 13, 0, 0, 0, 15, 0, 14, 0, 14, 0, 13, 0, 13, 0, 15, 15, 15, 0, 14, 14, 14, 0, 13, 13, 13, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub const SPR_SCORE_500: Sprite4 = Sprite4 { w: 12, h: 6, pixels: SPR_SCORE_500_DATA };

pub const LANDER_FRAMES: [Sprite4; 3] = [SPR_LANDER_0, SPR_LANDER_1, SPR_LANDER_2];
pub const BAITER_FRAMES: [Sprite4; 3] = [SPR_BAITER_0, SPR_BAITER_1, SPR_BAITER_2];
pub const BOMBER_FRAMES: [Sprite4; 4] = [SPR_BOMBER_0, SPR_BOMBER_1, SPR_BOMBER_2, SPR_BOMBER_3];
pub const POD_FRAMES: [Sprite4; 2] = [SPR_POD_0, SPR_POD_1];
pub const HUMANOID_FRAMES: [Sprite4; 2] = [SPR_HUMANOID_0, SPR_HUMANOID_1];
pub const MINE_FRAMES: [Sprite4; 2] = [SPR_MINE_0, SPR_MINE_1];

/// Compact 5x7 1bpp pixel font (5 bytes per glyph, 5 bits wide MSB->LSB) for crisp Williams HUD & Attract text.
pub fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0x70, 0x88, 0x98, 0xA8, 0xC8, 0x88, 0x70],
        '1' => [0x20, 0x60, 0x20, 0x20, 0x20, 0x20, 0x70],
        '2' => [0x70, 0x88, 0x08, 0x10, 0x20, 0x40, 0xF8],
        '3' => [0xF8, 0x10, 0x20, 0x10, 0x08, 0x88, 0x70],
        '4' => [0x10, 0x30, 0x50, 0x90, 0xF8, 0x10, 0x10],
        '5' => [0xF8, 0x80, 0xF0, 0x08, 0x08, 0x88, 0x70],
        '6' => [0x30, 0x40, 0x80, 0xF0, 0x88, 0x88, 0x70],
        '7' => [0xF8, 0x08, 0x10, 0x20, 0x40, 0x40, 0x40],
        '8' => [0x70, 0x88, 0x88, 0x70, 0x88, 0x88, 0x70],
        '9' => [0x70, 0x88, 0x88, 0x78, 0x08, 0x10, 0x60],
        'A' => [0x70, 0x88, 0x88, 0xF8, 0x88, 0x88, 0x88],
        'B' => [0xF0, 0x88, 0x88, 0xF0, 0x88, 0x88, 0xF0],
        'C' => [0x70, 0x88, 0x80, 0x80, 0x80, 0x88, 0x70],
        'D' => [0xE0, 0x90, 0x88, 0x88, 0x88, 0x90, 0xE0],
        'E' => [0xF8, 0x80, 0x80, 0xF0, 0x80, 0x80, 0xF8],
        'F' => [0xF8, 0x80, 0x80, 0xF0, 0x80, 0x80, 0x80],
        'G' => [0x70, 0x88, 0x80, 0xB8, 0x88, 0x88, 0x70],
        'H' => [0x88, 0x88, 0x88, 0xF8, 0x88, 0x88, 0x88],
        'I' => [0x70, 0x20, 0x20, 0x20, 0x20, 0x20, 0x70],
        'J' => [0x38, 0x10, 0x10, 0x10, 0x10, 0x90, 0x60],
        'K' => [0x88, 0x90, 0xA0, 0xC0, 0xA0, 0x90, 0x88],
        'L' => [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0xF8],
        'M' => [0x88, 0xD8, 0xA8, 0xA8, 0x88, 0x88, 0x88],
        'N' => [0x88, 0xC8, 0xA8, 0x98, 0x88, 0x88, 0x88],
        'O' => [0x70, 0x88, 0x88, 0x88, 0x88, 0x88, 0x70],
        'P' => [0xF0, 0x88, 0x88, 0xF0, 0x80, 0x80, 0x80],
        'Q' => [0x70, 0x88, 0x88, 0x88, 0xA8, 0x90, 0x68],
        'R' => [0xF0, 0x88, 0x88, 0xF0, 0xA0, 0x90, 0x88],
        'S' => [0x70, 0x88, 0x80, 0x70, 0x08, 0x88, 0x70],
        'T' => [0xF8, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20],
        'U' => [0x88, 0x88, 0x88, 0x88, 0x88, 0x88, 0x70],
        'V' => [0x88, 0x88, 0x88, 0x88, 0x50, 0x50, 0x20],
        'W' => [0x88, 0x88, 0x88, 0xA8, 0xA8, 0xD8, 0x88],
        'X' => [0x88, 0x88, 0x50, 0x20, 0x50, 0x88, 0x88],
        'Y' => [0x88, 0x88, 0x50, 0x20, 0x20, 0x20, 0x20],
        'Z' => [0xF8, 0x08, 0x10, 0x20, 0x40, 0x80, 0xF8],
        '-' => [0x00, 0x00, 0x00, 0xF8, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x60, 0x60],
        ':' => [0x00, 0x60, 0x60, 0x00, 0x60, 0x60, 0x00],
        '!' => [0x20, 0x20, 0x20, 0x20, 0x20, 0x00, 0x20],
        '/' => [0x08, 0x10, 0x10, 0x20, 0x40, 0x40, 0x80],
        ' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        _ => [0x00; 7],
    }
}
