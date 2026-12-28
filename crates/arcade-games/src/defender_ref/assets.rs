//! Sprites, lettering and the 16-color palette.
//!
//! All artwork here was drawn for this project. Sprites are written as rows of palette
//! digits and turned into 4bpp indices at compile time; nothing comes from a game ROM.

#[derive(Clone, Copy, Debug)]
pub struct Sprite4 {
    pub w: usize,
    pub h: usize,
    pub pixels: &'static [u8],
}

/// Base 16-color palette as measured on the arcade display. Entries 0xA and 0xC-0xF are
/// animated at run time (see `render::palette`); the values here are their first phase.
pub const BASE_PALETTE: [[u8; 3]; 16] = [
    [0, 0, 0],       // 0x0: Transparent / Black
    [255, 255, 255], // 0x1: White
    [255, 0, 0],     // 0x2: Red
    [0, 174, 0],     // 0x3: Green
    [255, 174, 0],   // 0x4: Amber
    [38, 0, 160],    // 0x5: Blue
    [137, 137, 160], // 0x6: Hull grey
    [174, 81, 0],    // 0x7: Terrain brown
    [255, 0, 255],   // 0x8: Magenta
    [255, 255, 255], // 0x9: White
    [0, 255, 255],   // 0xA: Cycling text / laser color
    [255, 255, 0],   // 0xB: Yellow
    [255, 255, 255], // 0xC: Flashing (mutant, pod, bomb icon)
    [255, 0, 0],     // 0xD: Chasing (cockpit, bomber)
    [255, 174, 0],   // 0xE: Chasing
    [38, 0, 255],    // 0xF: Chasing
];

/// Turns rows of hex digits (`.` = transparent) into palette indices at compile time.
const fn parse_art<const N: usize>(rows: &[&str], w: usize) -> [u8; N] {
    assert!(rows.len() * w == N);
    let mut out = [0u8; N];
    let mut i = 0;
    while i < N {
        let row = rows[i / w].as_bytes();
        assert!(row.len() == w);
        out[i] = match row[i % w] {
            b'.' => 0,
            c @ b'0'..=b'9' => c - b'0',
            c @ b'A'..=b'F' => c - b'A' + 10,
            _ => panic!("sprite art uses only '.', 0-9 and A-F"),
        };
        i += 1;
    }
    out
}

macro_rules! sprite {
    ($w:expr, $h:expr, [$($row:expr),+ $(,)?]) => {{
        const DATA: [u8; $w * $h] = parse_art(&[$($row),+], $w);
        Sprite4 { w: $w, h: $h, pixels: &DATA }
    }};
}

/// Player ship. The laser leaves from the nose on row 4.
pub const SPR_SHIP_RIGHT: Sprite4 = sprite!(16, 6, [
    "66..............",
    ".666............",
    "2.6866..DEF.....",
    ".2666666666666..",
    "2688888866666693",
    "..66..888.......",
]);

pub const SPR_SHIP_LEFT: Sprite4 = sprite!(16, 6, [
    "..............66",
    "............666.",
    ".....FED..6686.2",
    "..6666666666662.",
    "3966666688888862",
    ".......888..66..",
]);

pub const SPR_LIFE_ICON: Sprite4 = sprite!(10, 4, [
    "66........",
    "2666.DE...",
    "2688666693",
    "..88......",
]);

pub const SPR_SMART_BOMB: Sprite4 = sprite!(6, 3, [
    "9999..",
    "99999C",
    "9999..",
]);

pub const SPR_LANDER_0: Sprite4 = sprite!(10, 8, [
    "....4.....",
    "..33333...",
    ".3443443..",
    ".3333333..",
    "3.33433.3.",
    "3..3.3..3.",
    ".3.3.3.3..",
    ".3.....3..",
]);

pub const SPR_LANDER_1: Sprite4 = sprite!(10, 8, [
    "....4.....",
    "..33333...",
    ".4334334..",
    ".3333333..",
    "3.33433.3.",
    "3..3.3..3.",
    ".3.3.3.3..",
    ".3.....3..",
]);

pub const SPR_LANDER_2: Sprite4 = sprite!(10, 8, [
    "....4.....",
    "..33333...",
    ".3333333..",
    ".3333333..",
    "3.33433.3.",
    "3..3.3..3.",
    ".3.3.3.3..",
    ".3.....3..",
]);

pub const SPR_MUTANT: Sprite4 = sprite!(10, 8, [
    ".C..C..C..",
    "..CCCCC...",
    ".3C8C8C3..",
    "3.CCCCC.3.",
    "3..8C8..3.",
    "..3.7.3...",
    ".3..7..3..",
    "3...7...3.",
]);

pub const SPR_BAITER_0: Sprite4 = sprite!(12, 4, [
    "33...3...33.",
    ".33..7..33..",
    "..3347433...",
    "....333.....",
]);

pub const SPR_BAITER_1: Sprite4 = sprite!(12, 4, [
    "33...3...33.",
    ".33..4..33..",
    "..3344433...",
    "....333.....",
]);

pub const SPR_BAITER_2: Sprite4 = sprite!(12, 4, [
    "33...3...33.",
    ".337.4.733..",
    "..3344433...",
    "....333.....",
]);

pub const SPR_BOMBER_0: Sprite4 = sprite!(8, 8, [
    "88.D....",
    "8.DED...",
    ".DEEED..",
    "DEEFEED.",
    ".DEEED..",
    "..DED.8.",
    "...D.88.",
    "........",
]);

pub const SPR_BOMBER_1: Sprite4 = sprite!(8, 8, [
    ".88D8...",
    "..DED...",
    ".DEEED..",
    "DEEFEED.",
    ".DEEED..",
    "..DED...",
    "..8D88..",
    "........",
]);

pub const SPR_BOMBER_2: Sprite4 = sprite!(8, 8, [
    "...D.88.",
    "..DED.8.",
    ".DEEED..",
    "DEEFEED.",
    ".DEEED..",
    "8.DED...",
    "88.D....",
    "........",
]);

pub const SPR_BOMBER_3: Sprite4 = sprite!(8, 8, [
    "...D....",
    "8.DED...",
    "8DEEED8.",
    "DEEFEED.",
    "8DEEED8.",
    "..DED.8.",
    "...D....",
    "........",
]);

pub const SPR_POD_0: Sprite4 = sprite!(8, 8, [
    "..888...",
    ".8D.E8..",
    "8.CCC.8.",
    "8ECFCD8.",
    "8.CCC.8.",
    ".8D.E8..",
    "..888...",
    "........",
]);

pub const SPR_POD_1: Sprite4 = sprite!(8, 8, [
    "..888...",
    ".8E.D8..",
    "8.CCC.8.",
    "8DCFCE8.",
    "8.CCC.8.",
    ".8E.D8..",
    "..888...",
    "........",
]);

pub const SPR_SWARMER: Sprite4 = sprite!(6, 4, [
    ".222..",
    "23.32.",
    "22222.",
    "2...2.",
]);

pub const SPR_HUMANOID_0: Sprite4 = sprite!(4, 8, [
    ".33.",
    ".44.",
    "888.",
    "8884",
    ".88.",
    ".77.",
    "7.7.",
    "7.7.",
]);

pub const SPR_HUMANOID_1: Sprite4 = sprite!(4, 8, [
    ".33.",
    ".44.",
    ".888",
    "4888",
    ".88.",
    ".77.",
    ".7.7",
    ".7.7",
]);

pub const SPR_MINE_0: Sprite4 = sprite!(4, 3, [
    ".A..",
    "A.A.",
    ".A..",
]);

pub const SPR_MINE_1: Sprite4 = sprite!(4, 3, [
    "A.A.",
    "....",
    "A.A.",
]);

pub const SPR_SCORE_250: Sprite4 = sprite!(12, 6, [
    "11..111..1..",
    "..1.1...1.1.",
    ".1..11..1.1.",
    "1.....1.1.1.",
    "111.11...1..",
    "............",
]);

pub const SPR_SCORE_500: Sprite4 = sprite!(12, 6, [
    "DDD..E...F..",
    "D...E.E.F.F.",
    "DD..E.E.F.F.",
    "..D.E.E.F.F.",
    "DD...E...F..",
    "............",
]);

pub const LANDER_FRAMES: [Sprite4; 3] = [SPR_LANDER_0, SPR_LANDER_1, SPR_LANDER_2];
pub const BAITER_FRAMES: [Sprite4; 3] = [SPR_BAITER_0, SPR_BAITER_1, SPR_BAITER_2];
pub const BOMBER_FRAMES: [Sprite4; 4] = [SPR_BOMBER_0, SPR_BOMBER_1, SPR_BOMBER_2, SPR_BOMBER_3];
pub const POD_FRAMES: [Sprite4; 2] = [SPR_POD_0, SPR_POD_1];
pub const HUMANOID_FRAMES: [Sprite4; 2] = [SPR_HUMANOID_0, SPR_HUMANOID_1];
pub const MINE_FRAMES: [Sprite4; 2] = [SPR_MINE_0, SPR_MINE_1];

/// Terrain debris thrown up when the planet is destroyed.
pub const SPR_RUBBLE: Sprite4 = sprite!(12, 6, [
    "...77..777..",
    ".77777777E7.",
    "777E77777777",
    "7777777D7777",
    ".7D777777E7.",
    "..777..777..",
]);

/// Seven-row blocky lettering with the arcade's heavy right-hand (or left-hand) stems.
/// Rows are strings so the shapes stay readable; width varies per glyph.
pub fn glyph(ch: char) -> [&'static str; 7] {
    match ch.to_ascii_uppercase() {
        '0' => ["#####", "#..##", "#..##", "#..##", "#..##", "#..##", "#####"],
        '1' => ["..###", ".####", "##.##", "...##", "...##", "...##", "...##"],
        '2' => ["#####", "#..##", "...##", "..##.", ".#...", "#....", "#####"],
        '3' => ["#####", "...##", "...##", ".####", "...##", "...##", "#####"],
        '4' => ["..###", ".#.##", "#..##", "#####", "...##", "...##", "...##"],
        '5' => ["#####", "##...", "##...", "#####", "...##", "...##", "#####"],
        '6' => ["#####", "##...", "##...", "#####", "##..#", "##..#", "#####"],
        '7' => ["#####", "...##", "..##.", "..#..", ".##..", ".##..", ".##.."],
        '8' => ["#####", "#..##", "#..##", "#####", "#..##", "#..##", "#####"],
        '9' => ["#####", "#..##", "#..##", "#####", "...##", "...##", "...##"],
        'A' => ["#####", "#..##", "#..##", "#####", "#..##", "#..##", "#..##"],
        'B' => ["#####", "#..##", "#..##", "#####", "#..##", "#..##", "#####"],
        'C' => ["#####", "##...", "##...", "##...", "##...", "##...", "#####"],
        'D' => ["####.", "#..##", "#..##", "#..##", "#..##", "#..##", "####."],
        'E' => ["#####", "##...", "##...", "####.", "##...", "##...", "#####"],
        'F' => ["#####", "##...", "##...", "####.", "##...", "##...", "##..."],
        'G' => ["#####", "##...", "##...", "##.##", "##..#", "##..#", "#####"],
        'H' => ["##..#", "##..#", "##..#", "#####", "##..#", "##..#", "##..#"],
        'I' => ["##", "##", "##", "##", "##", "##", "##"],
        'J' => ["...##", "...##", "...##", "...##", "...##", "#..##", "#####"],
        'K' => ["#...#", "#..#.", "#.#..", "###..", "#.#..", "#..#.", "#...#"],
        'L' => ["##...", "##...", "##...", "##...", "##...", "##...", "#####"],
        'M' => ["#######", "##.#.##", "##.#.##", "##.#.##", "##...##", "##...##", "##...##"],
        'N' => ["#####", "##..#", "##..#", "##..#", "##..#", "##..#", "##..#"],
        'O' => ["#####", "##..#", "##..#", "##..#", "##..#", "##..#", "#####"],
        'P' => ["#####", "##..#", "##..#", "#####", "##...", "##...", "##..."],
        'Q' => ["#####", "##..#", "##..#", "##..#", "##.##", "##..#", "####."],
        'R' => ["#####", "##..#", "##..#", "#####", "##.#.", "##..#", "##..#"],
        'S' => ["#####", "##...", "##...", "#####", "...##", "...##", "#####"],
        'T' => ["######", "..##..", "..##..", "..##..", "..##..", "..##..", "..##.."],
        'U' => ["##..#", "##..#", "##..#", "##..#", "##..#", "##..#", "#####"],
        'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
        'W' => ["##.#.#", "##.#.#", "##.#.#", "##.#.#", "##.#.#", "##.#.#", ".#.#.."],
        'X' => ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
        'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        'Z' => ["#####", "...##", "..##.", "..#..", ".##..", "##...", "#####"],
        '-' => [".....", ".....", ".....", "#####", ".....", ".....", "....."],
        '.' => ["..", "..", "..", "..", "..", "..", "##"],
        ':' => ["..", "##", "##", "..", "##", "##", ".."],
        '!' => ["##", "##", "##", "##", "##", "..", "##"],
        '/' => ["...##", "...#.", "..#..", "..#..", "..#..", ".#...", "##..."],
        ' ' => [".."; 7],
        _ => ["....."; 7],
    }
}

/// Pixels a glyph advances the cursor: its width plus a three-pixel gap.
pub fn glyph_advance(ch: char) -> usize {
    glyph(ch)[0].len() + 3
}
