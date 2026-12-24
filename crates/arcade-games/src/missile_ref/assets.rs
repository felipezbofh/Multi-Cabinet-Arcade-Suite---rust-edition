#![allow(dead_code, unused_imports, clippy::all)]
// Embedded Missile Command bitmaps, font glyphs, and Atari 1980 wave palettes.
// Zero external ROM dependencies at build or runtime.

#[derive(Clone, Copy, Debug)]
pub struct WaveColors {
    pub ground: [u8; 3],
    pub city_base: [u8; 3],
    pub city_trim: [u8; 3],
    pub silo_missile: [u8; 3],
    pub friendly_trail: [u8; 3],
    pub enemy_trail: [u8; 3],
    pub bomber: [u8; 3],
    pub hud: [u8; 3],
}

pub const COL_BLACK: [u8; 3] = [0, 0, 0];
pub const COL_RED: [u8; 3] = [255, 24, 24];
pub const COL_GREEN: [u8; 3] = [32, 236, 32];
pub const COL_BLUE: [u8; 3] = [36, 108, 255];
pub const COL_YELLOW: [u8; 3] = [255, 232, 24];
pub const COL_MAGENTA: [u8; 3] = [248, 48, 248];
pub const COL_CYAN: [u8; 3] = [32, 236, 255];
pub const COL_WHITE: [u8; 3] = [248, 248, 255];

pub const WAVE_SCHEMES: [WaveColors; 6] = [
    // Waves 1-2: Classic Yellow terrain, Blue cities & trails, Red enemy
    WaveColors {
        ground: COL_YELLOW,
        city_base: COL_BLUE,
        city_trim: COL_CYAN,
        silo_missile: COL_BLUE,
        friendly_trail: COL_BLUE,
        enemy_trail: COL_RED,
        bomber: COL_MAGENTA,
        hud: COL_RED,
    },
    // Waves 3-4: Magenta terrain, Cyan cities, Red enemy
    WaveColors {
        ground: COL_MAGENTA,
        city_base: COL_CYAN,
        city_trim: COL_YELLOW,
        silo_missile: COL_BLUE,
        friendly_trail: COL_CYAN,
        enemy_trail: COL_GREEN,
        bomber: COL_YELLOW,
        hud: COL_YELLOW,
    },
    // Waves 5-6: Cyan terrain, Red/Yellow cities
    WaveColors {
        ground: COL_CYAN,
        city_base: COL_RED,
        city_trim: COL_YELLOW,
        silo_missile: COL_YELLOW,
        friendly_trail: COL_GREEN,
        enemy_trail: COL_MAGENTA,
        bomber: COL_RED,
        hud: COL_CYAN,
    },
    // Waves 7-8: Green terrain, Blue/Yellow cities
    WaveColors {
        ground: COL_GREEN,
        city_base: COL_BLUE,
        city_trim: COL_YELLOW,
        silo_missile: COL_RED,
        friendly_trail: COL_YELLOW,
        enemy_trail: COL_RED,
        bomber: COL_CYAN,
        hud: COL_GREEN,
    },
    // Waves 9-10: Red terrain, Cyan/White cities
    WaveColors {
        ground: COL_RED,
        city_base: COL_CYAN,
        city_trim: COL_WHITE,
        silo_missile: COL_YELLOW,
        friendly_trail: COL_CYAN,
        enemy_trail: COL_YELLOW,
        bomber: COL_GREEN,
        hud: COL_YELLOW,
    },
    // Waves 11+: High-contrast Neon Blue/Magenta night alert
    WaveColors {
        ground: COL_BLUE,
        city_base: COL_YELLOW,
        city_trim: COL_RED,
        silo_missile: COL_WHITE,
        friendly_trail: COL_MAGENTA,
        enemy_trail: COL_GREEN,
        bomber: COL_YELLOW,
        hud: COL_RED,
    },
];

/// 16x10 Atari Missile Command City Silhouette (0=transp, 1=base, 2=window/trim)
pub const CITY_SPRITE: [[u8; 16]; 10] = [
    [0,0,0,0,0,0,1,1,0,0,0,0,0,0,0,0],
    [0,0,0,1,0,0,1,2,1,0,0,1,1,0,0,0],
    [0,0,1,1,1,0,1,1,1,0,1,1,2,1,0,0],
    [0,0,1,2,1,0,1,2,1,0,1,2,1,1,0,0],
    [0,1,1,1,1,1,1,1,1,1,1,1,1,1,1,0],
    [1,1,2,1,1,2,1,1,2,1,1,2,1,1,1,1],
    [1,1,1,1,1,1,1,1,1,1,1,1,1,2,1,1],
    [1,2,1,1,2,1,1,2,1,1,2,1,1,1,1,1],
    [1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],
    [1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],
];

/// 16x5 Destroyed City Rubble
pub const CITY_RUIN: [[u8; 16]; 5] = [
    [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
    [0,0,1,0,0,0,1,0,0,1,0,0,0,0,0,0],
    [0,1,1,1,0,1,1,1,0,1,1,0,0,1,0,0],
    [1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,0],
    [1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],
];

/// 14x8 Heavy Bomber Plane (flying right; flip horizontally for left)
pub const BOMBER_SPRITE: [[u8; 14]; 8] = [
    [0,0,0,1,1,0,0,0,0,0,0,0,0,0],
    [0,0,1,2,1,1,0,0,0,0,0,0,0,0],
    [1,1,1,1,1,1,1,1,1,1,0,0,0,0],
    [1,2,1,1,2,2,1,1,1,1,1,1,2,0],
    [0,1,1,1,1,1,1,1,1,1,1,1,1,1],
    [0,0,0,1,1,1,1,0,0,0,0,0,0,0],
    [0,0,1,1,1,0,0,0,0,0,0,0,0,0],
    [0,1,1,0,0,0,0,0,0,0,0,0,0,0],
];

/// 10x10 Killer Orbital Satellite
pub const SATELLITE_SPRITE: [[u8; 10]; 10] = [
    [0,0,0,0,1,1,0,0,0,0],
    [0,1,0,1,2,2,1,0,1,0],
    [0,0,1,2,1,1,2,1,0,0],
    [0,1,2,1,2,2,1,2,1,0],
    [1,2,1,2,1,1,2,1,2,1],
    [1,2,1,2,1,1,2,1,2,1],
    [0,1,2,1,2,2,1,2,1,0],
    [0,0,1,2,1,1,2,1,0,0],
    [0,1,0,1,2,2,1,0,1,0],
    [0,0,0,0,1,1,0,0,0,0],
];

/// Crisp 5x7 uppercase bitmap font rows (each byte's upper 5 bits = pixels)
pub fn glyph_rows(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ':' => [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        _ => [0; 7],
    }
}
