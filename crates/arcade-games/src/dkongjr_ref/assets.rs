//! Lettering, colours and sprites.
//!
//! All artwork here was drawn for this project as text pixel art. Nothing comes from a
//! game ROM. Each character in a sprite row picks a colour (see [`color`]); `.` is clear.

pub type Rgb = [u8; 3];

pub const BLACK: Rgb = [0, 0, 0];
pub const WHITE: Rgb = [254, 252, 255];
pub const RED: Rgb = [232, 7, 10];
pub const ORANGE: Rgb = [242, 156, 20];
pub const BROWN: Rgb = [177, 81, 13];
pub const PEACH: Rgb = [245, 188, 160];
pub const YELLOW: Rgb = [246, 218, 24];
pub const GREEN: Rgb = [17, 239, 18];
pub const CYAN: Rgb = [20, 243, 255];
pub const BLUE: Rgb = [4, 3, 255];
pub const LILAC: Rgb = [118, 115, 255];
pub const PURPLE: Rgb = [168, 40, 248];
pub const MAGENTA: Rgb = [235, 12, 255];
pub const PINK: Rgb = [254, 222, 232];
pub const PINK_PIPE: Rgb = [235, 90, 255];
pub const SKY: Rgb = [60, 214, 255];

pub fn color(c: u8) -> Option<Rgb> {
    Some(match c {
        b'w' => WHITE,
        b'i' => PINK,
        b'r' => RED,
        b'o' => ORANGE,
        b'n' => BROWN,
        b'p' => PEACH,
        b'y' => YELLOW,
        b'g' => GREEN,
        b'c' => CYAN,
        b'b' => BLUE,
        b'l' => LILAC,
        b'v' => PURPLE,
        b'm' => MAGENTA,
        b'k' => BLACK,
        _ => return None,
    })
}

pub type Sprite = &'static [&'static str];

/// One 8x8 block of the stitched girder.
pub const GIRDER: Sprite = &[
    "pppppppp",
    "oppooooo",
    "oooopooo",
    "oooooooo",
    "okkkoooo",
    "ooookkko",
    "oooooook",
    "pppooopp",
];

pub const WATER: Sprite = &[
    "........",
    "..c.....",
    ".ccc..c.",
    "cccccccc",
    "wccccwcc",
    "cwwcccwc",
    "ckccckkc",
    "cckccccc",
];

/// Middle block of an island cap.
pub const GRASS: Sprite = &[
    ".gggggg.",
    "gggggggg",
    "gwgggwgg",
    "wgggwggg",
    "gggggggg",
    "gggggggg",
    "gkgggkgg",
    "okookoko",
];

/// Left end of an island cap; mirrored for the right.
pub const GRASS_END: Sprite = &[
    "....gggg",
    "..gggggg",
    ".gggwggg",
    "gggwgggg",
    "gggggggg",
    ".ggggggg",
    "..gkgggk",
    ".....koo",
];

/// Bark of an island trunk.
pub const TRUNK: Sprite = &[
    "oooooooo",
    "oooooooo",
    "oooooooo",
    "okoooooo",
    "ookooko.",
    "oookkooo",
    "oooooooo",
    "oooooooo",
];

/// Leaf sprouting left of a vine.
pub const LEAF_L: Sprite = &[
    "..gg",
    ".g..",
    "gg..",
];

/// Title lettering; the outline is added when drawn.
pub const LOGO_TOP: Sprite = &[
    "XXXXXX....XXXXXXXX..XXX..XXX.XXX..XXX.XXXXXXX.XXX..XXX.....XXX..XXX..XXXXXXXX..XXX..XXX...XXXXX.",
    "XXXXXXX..XXXXXXXXXX.XXXX.XXX.XXX..XXX.XXXXXXX.XXX..XXX.....XXX..XXX.XXXXXXXXXX.XXXX.XXX..XXXXXXX",
    "XXX.XXXX.XXXXXXXXXX.XXXX.XXX.XXX.XXX..XXX.....XXX..XXX.....XXX.XXX..XXXXXXXXXX.XXXX.XXX.XXXX.XXX",
    "XXX..XXX.XXXXXXXXXX.XXXXXXXX.XXXXXX...XXX.....XXXXXXXX.....XXXXXX...XXXXXXXXXX.XXXXXXXX.XXX.....",
    "XXX..XXX.XXXXsXXXXX.XXXXXXXX.XXXXX....XXXXXX...XXXXXX......XXXXX....XXXXsXXXXX.XXXXXXXX.XXX.....",
    "XXX..XXX.XXsssssXXX.XXXXXXXX.XXXXX....XXXXXX....XXXX.......XXXXX....XXsssssXXX.XXXXXXXX.XXX.XXXX",
    "XXX..XXX.XXXsssXXXX.XXX.XXXX.XXXXXX...XXX.......XXX........XXXXXX...XXXsssXXXX.XXX.XXXX.XXX.XXXX",
    "XXX..XXX.XXXsXsXXXX.XXX.XXXX.XXX.XXX..XXX.......XXX........XXX.XXX..XXXsXsXXXX.XXX.XXXX.XXX..XXX",
    "XXX.XXXX.XXXXXXXXXX.XXX..XXX.XXX.XXX..XXX.......XXX........XXX.XXX..XXXXXXXXXX.XXX..XXX.XXXX.XXX",
    "XXXXXXX..XXXXXXXXXX.XXX..XXX.XXX..XXX.XXXXXXX...XXX........XXX..XXX.XXXXXXXXXX.XXX..XXX..XXXXXXX",
    "XXXXXX....XXXXXXXX..XXX..XXX.XXX..XXX.XXXXXXX...XXX........XXX..XXX..XXXXXXXX..XXX..XXX...XXXXX.",
];

pub const LOGO_BOTTOM: Sprite = &[
    "....XXXXX.XXXX..XXXX.XXXX...XXX.XXXXX...XXXXXXXXXXX...XXXXXXXXX..",
    "....XXXXX.XXXX..XXXX.XXXXX..XXX.XXXXX..XXXXXXXXXXXXX..XXXXXXXXXX.",
    "....XXXXX.XXXX..XXXX.XXXXX..XXX.XXXXX.XXXXXXXXXXXXXXX.XXXXXXXXXXX",
    ".....XXXX.XXXX..XXXX.XXXXXX.XXX.XXXXX.XXXXXXXXXXXXXXX.XXXX...XXXX",
    ".....XXXX.XXXX..XXXX.XXXXXX.XXX.XXXXX.XXXXXXXXXXXXXXX.XXXX...XXXX",
    ".....XXXX.XXXX..XXXX.XXXXXXXXXX.XXXXX.XXXXXXXsXXXXXXX.XXXX...XXXX",
    ".....XXXX.XXXX..XXXX.XXXXXXXXXX.XXXXX.XXXXXXsssXXXXXX.XXXX..XXXXX",
    ".....XXXX.XXXX..XXXX.XXXXXXXXXX.XXXXX.XXXsssssssssXXX.XXXXXXXXXX.",
    ".....XXXX.XXXX..XXXX.XXX.XXXXXX.XXXXX.XXXXsssssssXXXX.XXXXXXXXX..",
    ".....XXXX.XXXX..XXXX.XXX.XXXXXX.XXXXX.XXXXXsssssXXXXX.XXXXXXXX...",
    ".....XXXX.XXXX..XXXX.XXX..XXXXX.XXXXX.XXXXXssXssXXXXX.XXXXXXXXX..",
    ".....XXXX.XXXX..XXXX.XXX..XXXXX.XXXXX.XXXXssXXXssXXXX.XXXX.XXXX..",
    "XXX..XXXX.XXXX..XXXX.XXX...XXXX.XXXXX.XXXXXXXXXXXXXXX.XXXX.XXXXX.",
    "XXXX.XXXX.XXXXXXXXXX.XXX...XXXX.XXXXX.XXXXXXXXXXXXXXX.XXXX..XXXX.",
    "XXXXXXXXX.XXXXXXXXXX.XXX....XXX.XXXXX.XXXXXXXXXXXXXXX.XXXX..XXXXX",
    ".XXXXXXX...XXXXXXXX..XXX....XXX.XXXXX..XXXXXXXXXXXXX..XXXX...XXXX",
    "..XXXXX.....XXXXXX...XXX....XXX.XXXXX...XXXXXXXXXXX...XXXX...XXXX",
];

/// Seven-by-seven lettering; bit 6 is the left column.
pub fn glyph(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [28, 38, 99, 99, 99, 50, 28],
        '1' => [12, 28, 12, 12, 12, 12, 63],
        '2' => [62, 99, 7, 30, 60, 112, 127],
        '3' => [63, 6, 12, 30, 3, 99, 62],
        '4' => [14, 30, 54, 102, 127, 6, 6],
        '5' => [126, 96, 126, 3, 3, 99, 62],
        '6' => [30, 48, 96, 126, 99, 99, 62],
        '7' => [127, 99, 6, 12, 24, 24, 24],
        '8' => [60, 98, 114, 60, 79, 67, 62],
        '9' => [62, 99, 99, 63, 3, 6, 60],
        'A' => [28, 54, 99, 99, 127, 99, 99],
        'B' => [126, 99, 99, 126, 99, 99, 126],
        'C' => [30, 51, 96, 96, 96, 51, 30],
        'D' => [124, 102, 99, 99, 99, 102, 124],
        'E' => [127, 96, 96, 126, 96, 96, 127],
        'F' => [127, 96, 96, 126, 96, 96, 96],
        'G' => [31, 48, 96, 103, 99, 51, 31],
        'H' => [99, 99, 99, 127, 99, 99, 99],
        'I' => [63, 12, 12, 12, 12, 12, 63],
        'J' => [7, 3, 3, 3, 99, 99, 62],
        'K' => [99, 102, 108, 120, 124, 110, 103],
        'L' => [48, 48, 48, 48, 48, 48, 63],
        'M' => [99, 119, 127, 127, 107, 99, 99],
        'N' => [99, 115, 123, 127, 111, 103, 99],
        'O' => [62, 99, 99, 99, 99, 99, 62],
        'P' => [126, 99, 99, 126, 96, 96, 96],
        'Q' => [62, 99, 99, 99, 111, 102, 61],
        'R' => [126, 99, 99, 126, 108, 102, 99],
        'S' => [60, 102, 96, 62, 3, 99, 62],
        'T' => [63, 12, 12, 12, 12, 12, 12],
        'U' => [99, 99, 99, 99, 99, 99, 62],
        'V' => [99, 99, 99, 119, 62, 28, 8],
        'W' => [99, 99, 107, 127, 127, 119, 99],
        'X' => [99, 119, 62, 28, 62, 119, 99],
        'Y' => [51, 51, 51, 30, 12, 12, 12],
        'Z' => [127, 7, 14, 28, 56, 112, 127],
        '-' => [0, 0, 0, 62, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 24, 24],
        '=' => [0, 0, 62, 0, 62, 0, 0],
        '!' => [28, 28, 28, 24, 24, 0, 24],
        _ => [0; 7],
    }
}
