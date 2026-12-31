// Bitmaps, font and wave colours, drawn for this remake.
// Zero external ROM dependencies at build or runtime.

#[derive(Clone, Copy, Debug)]
pub struct WaveColors {
    pub sky: [u8; 3],
    pub ground: [u8; 3],
    /// Incoming missiles, aircraft and the score.
    pub enemy: [u8; 3],
    /// The lower storeys of the cities.
    pub accent: [u8; 3],
    /// Cities, your missiles, the crosshair and most text.
    pub main: [u8; 3],
}

pub const COL_BLACK: [u8; 3] = [0, 0, 0];
pub const COL_RED: [u8; 3] = [255, 0, 0];
pub const COL_GREEN: [u8; 3] = [0, 255, 0];
pub const COL_BLUE: [u8; 3] = [0, 0, 255];
pub const COL_YELLOW: [u8; 3] = [255, 255, 0];
pub const COL_MAGENTA: [u8; 3] = [255, 0, 255];
pub const COL_CYAN: [u8; 3] = [0, 255, 255];
pub const COL_WHITE: [u8; 3] = [255, 255, 255];

/// The hardware has these pure colours only; a new set every two waves.
pub const WAVE_SCHEMES: [WaveColors; 10] = [
    WaveColors { sky: COL_BLACK, ground: COL_YELLOW, enemy: COL_RED, accent: COL_CYAN, main: COL_BLUE }, // waves 1-2
    WaveColors { sky: COL_BLACK, ground: COL_YELLOW, enemy: COL_GREEN, accent: COL_CYAN, main: COL_BLUE }, // waves 3-4
    WaveColors { sky: COL_BLACK, ground: COL_BLUE, enemy: COL_RED, accent: COL_YELLOW, main: COL_GREEN }, // waves 5-6
    WaveColors { sky: COL_BLACK, ground: COL_RED, enemy: COL_YELLOW, accent: COL_YELLOW, main: COL_BLUE }, // waves 7-8
    WaveColors { sky: COL_BLUE, ground: COL_YELLOW, enemy: COL_RED, accent: COL_MAGENTA, main: COL_BLACK }, // waves 9-10
    WaveColors { sky: COL_CYAN, ground: COL_YELLOW, enemy: COL_RED, accent: COL_BLACK, main: COL_BLUE }, // waves 11-12
    WaveColors { sky: COL_MAGENTA, ground: COL_GREEN, enemy: COL_BLACK, accent: COL_BLACK, main: COL_YELLOW }, // waves 13-14
    WaveColors { sky: COL_YELLOW, ground: COL_GREEN, enemy: COL_BLACK, accent: COL_WHITE, main: COL_RED }, // waves 15-16
    WaveColors { sky: COL_WHITE, ground: COL_RED, enemy: COL_MAGENTA, accent: COL_YELLOW, main: COL_GREEN }, // waves 17-18
    WaveColors { sky: COL_RED, ground: COL_YELLOW, enemy: COL_BLACK, accent: COL_CYAN, main: COL_BLUE }, // waves 19-20
];

/// The order explosions flash through, two frames each.
pub const BLAST_COLORS: [[u8; 3]; 6] = [COL_WHITE, COL_YELLOW, COL_MAGENTA, COL_RED, COL_CYAN, COL_GREEN];

/// Top of the ground as (x, y) corners, drawn with straight lines between.
pub const GROUND_PROFILE: &[(i32, i32)] = &[
    (0, 215), (5, 212), (11, 206), (14, 208), (26, 208), (29, 206), (35, 213), (38, 216), (50, 216), (53, 213), (56, 216),
    (62, 217), (74, 218), (101, 218), (103, 216), (108, 215), (112, 207), (114, 206), (117, 208), (129, 208), (132, 206),
    (136, 214), (140, 215), (163, 215), (169, 212), (189, 212), (195, 217), (216, 217), (222, 214), (230, 207), (233, 206),
    (236, 208), (246, 208), (249, 206), (253, 209), (255, 214),
];

/// A city skyline (0 = clear, 1 = main, 2 = second colour)
pub const CITY_SPRITE: [[u8; 16]; 9] = [
    [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0],
    [0, 0, 1, 1, 0, 1, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 0, 0, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 0],
    [0, 1, 1, 1, 2, 2, 1, 1, 1, 1, 1, 1, 0, 1, 1, 0],
    [1, 1, 2, 2, 2, 2, 1, 2, 2, 1, 2, 1, 1, 2, 1, 1],
    [1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1],
    [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2],
];

/// What is left of a city (0 = clear, 1 = main, 2 = second colour)
pub const CITY_RUIN: [[u8; 16]; 5] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0],
    [0, 1, 1, 0, 1, 1, 1, 0, 0, 1, 1, 1, 0, 0, 1, 0],
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
];

/// Attack jet, flying right (0 = clear, 1 = main, 2 = second colour)
pub const BOMBER_SPRITE: [[u8; 14]; 10] = [
    [0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    [0, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    [0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];

/// Spiked satellite (0 = clear, 1 = main, 2 = second colour)
pub const SATELLITE_SPRITE: [[u8; 13]; 13] = [
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    [0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0],
    [0, 0, 1, 0, 0, 1, 1, 1, 0, 0, 1, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 2, 2, 2, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 2, 2, 2, 2, 2, 1, 1, 0, 0],
    [0, 1, 1, 1, 2, 2, 2, 2, 2, 1, 1, 1, 0],
    [0, 0, 1, 1, 2, 2, 2, 2, 2, 1, 1, 0, 0],
    [0, 0, 0, 1, 1, 2, 2, 2, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 0, 0, 1, 1, 1, 0, 0, 1, 0, 0],
    [0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
];

/// One interceptor waiting in a base (0 = clear, 1 = main, 2 = second colour)
pub const MISSILE_SPRITE: [[u8; 3]; 5] = [
    [0, 1, 0],
    [0, 1, 0],
    [1, 1, 1],
    [1, 0, 1],
    [1, 0, 1],
];

/// 7x7 glyph rows in an 8x8 cell; bit 6 is the leftmost pixel.
pub fn glyph_rows(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0b0011100, 0b0100110, 0b1100011, 0b1100011, 0b1100011, 0b0110010, 0b0011100],
        '1' => [0b0001100, 0b0011100, 0b0001100, 0b0001100, 0b0001100, 0b0001100, 0b0111111],
        '2' => [0b0111110, 0b1100011, 0b0000111, 0b0011110, 0b0111100, 0b1110000, 0b1111111],
        '3' => [0b0111111, 0b0000110, 0b0001100, 0b0011110, 0b0000011, 0b1100011, 0b0111110],
        '4' => [0b0001110, 0b0011110, 0b0110110, 0b1100110, 0b1111111, 0b0000110, 0b0000110],
        '5' => [0b1111110, 0b1100000, 0b1111110, 0b0000011, 0b0000011, 0b1100011, 0b0111110],
        '6' => [0b0011110, 0b0110000, 0b1100000, 0b1111110, 0b1100011, 0b1100011, 0b0111110],
        '7' => [0b1111111, 0b1100011, 0b0000110, 0b0001100, 0b0011000, 0b0011000, 0b0011000],
        '8' => [0b0111100, 0b1100010, 0b1110010, 0b0111100, 0b1001111, 0b1000011, 0b0111110],
        '9' => [0b0111110, 0b1100011, 0b1100011, 0b0111111, 0b0000011, 0b0000110, 0b0111100],
        'A' => [0b0011100, 0b0110110, 0b1100011, 0b1100011, 0b1111111, 0b1100011, 0b1100011],
        'B' => [0b1111110, 0b1100011, 0b1100011, 0b1111110, 0b1100011, 0b1100011, 0b1111110],
        'C' => [0b0011110, 0b0110011, 0b1100000, 0b1100000, 0b1100000, 0b0110011, 0b0011110],
        'D' => [0b1111100, 0b1100110, 0b1100011, 0b1100011, 0b1100011, 0b1100110, 0b1111100],
        'E' => [0b1111111, 0b1100000, 0b1100000, 0b1111110, 0b1100000, 0b1100000, 0b1111111],
        'F' => [0b1111111, 0b1100000, 0b1100000, 0b1111110, 0b1100000, 0b1100000, 0b1100000],
        'G' => [0b0011111, 0b0110000, 0b1100000, 0b1100111, 0b1100011, 0b0110011, 0b0011111],
        'H' => [0b1100011, 0b1100011, 0b1100011, 0b1111111, 0b1100011, 0b1100011, 0b1100011],
        'I' => [0b0111111, 0b0001100, 0b0001100, 0b0001100, 0b0001100, 0b0001100, 0b0111111],
        'J' => [0b0000111, 0b0000011, 0b0000011, 0b0000011, 0b1100011, 0b1100011, 0b0111110],
        'K' => [0b1100011, 0b1100110, 0b1101100, 0b1111000, 0b1111100, 0b1101110, 0b1100111],
        'L' => [0b0110000, 0b0110000, 0b0110000, 0b0110000, 0b0110000, 0b0110000, 0b0111111],
        'M' => [0b1100011, 0b1110111, 0b1111111, 0b1111111, 0b1101011, 0b1100011, 0b1100011],
        'N' => [0b1100011, 0b1110011, 0b1111011, 0b1111111, 0b1101111, 0b1100111, 0b1100011],
        'O' => [0b0111110, 0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b0111110],
        'P' => [0b1111110, 0b1100011, 0b1100011, 0b1100011, 0b1111110, 0b1100000, 0b1100000],
        'Q' => [0b0111110, 0b1100011, 0b1100011, 0b1100011, 0b1101111, 0b1100110, 0b0111101],
        'R' => [0b1111110, 0b1100011, 0b1100011, 0b1100111, 0b1111100, 0b1101110, 0b1100111],
        'S' => [0b0111100, 0b1100110, 0b1100000, 0b0111110, 0b0000011, 0b1100011, 0b0111110],
        'T' => [0b0111111, 0b0001100, 0b0001100, 0b0001100, 0b0001100, 0b0001100, 0b0001100],
        'U' => [0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b0111110],
        'V' => [0b1100011, 0b1100011, 0b1100011, 0b1110111, 0b0111110, 0b0011100, 0b0001000],
        'W' => [0b1100011, 0b1100011, 0b1101011, 0b1111111, 0b1111111, 0b1110111, 0b1100011],
        'X' => [0b1100011, 0b1110111, 0b0111110, 0b0011100, 0b0111110, 0b1110111, 0b1100011],
        'Y' => [0b0110011, 0b0110011, 0b0110011, 0b0011110, 0b0001100, 0b0001100, 0b0001100],
        'Z' => [0b1111111, 0b0000111, 0b0001110, 0b0011100, 0b0111000, 0b1110000, 0b1111111],
        '-' => [0b0000000, 0b0000000, 0b0000000, 0b0111110, 0b0000000, 0b0000000, 0b0000000],
        '.' => [0b0000000, 0b0000000, 0b0000000, 0b0000000, 0b0000000, 0b0011000, 0b0011000],
        '!' => [0b0011000, 0b0011000, 0b0011000, 0b0011000, 0b0011000, 0b0000000, 0b0011000],
        _ => [0; 7],
    }
}
