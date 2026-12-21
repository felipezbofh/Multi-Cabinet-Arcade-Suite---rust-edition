#![allow(dead_code, unused_imports, clippy::all)]
//! Embedded pixel-art sprites, palettes, color remapping tables, stage palettes,
//! and arcade bitmap font glyphs for Teenage Mutant Ninja Turtles.
//! Zero external ROM or asset files are read at build or runtime.

/// 32-color master arcade palette (`[R, G, B]`).
/// Indices 8..=9 are dynamically remapped per-Turtle bandana color;
/// indices 13..=14 are dynamically remapped per-Foot-Clan uniform color.
pub const MASTER_PALETTE: [[u8; 3]; 32] = [
    [0, 0, 0],       // 0: Transparent
    [16, 16, 24],    // 1: '#' Outline Black / Deep Shadow
    [255, 255, 255], // 2: 'W' Pure White (eyes, teeth, blade gleam)
    [48, 202, 56],   // 3: 'G' Turtle Bright Green
    [22, 128, 34],   // 4: 'g' Turtle Dark Green shade
    [132, 244, 92],  // 5: 'L' Turtle Lime highlight
    [248, 208, 56],  // 6: 'Y' Plastron Yellow / Gold buckle
    [148, 86, 32],   // 7: 'B' Carapace Brown / Belt leather
    [32, 136, 255],  // 8: 'M' Bandana Primary (default Leo Blue)
    [16, 72, 178],   // 9: 'm' Bandana Shade
    [210, 148, 74],  // 10: 'T' Weapon Wood Tan (Bo / Nunchucks)
    [208, 222, 240], // 11: 'S' Steel Silver (Katana / Sai / Shredder armor)
    [118, 132, 156], // 12: 's' Dark Steel
    [166, 56, 226],  // 13: 'F' Foot Uniform Primary (default Purple)
    [96, 26, 148],   // 14: 'f' Foot Uniform Shade
    [54, 56, 72],    // 15: 'D' Charcoal Mask / Dark Metal
    [255, 242, 64],  // 16: 'E' Glowing Yellow Eyes / Sparks
    [236, 44, 36],   // 17: 'R' Flame / Pizza Pepperoni Red / Hydrant
    [255, 142, 24],  // 18: 'O' Flame Bright Orange
    [255, 220, 78],  // 19: 'Z' Pizza Melted Cheese Gold
    [234, 176, 122], // 20: 'K' Crust Tan / Skin Flesh
    [178, 116, 72],  // 21: 'k' Flesh / Wood Shadow
    [154, 160, 174], // 22: 'A' Rhino / Mouser Mid Gray
    [88, 94, 108],   // 23: 'a' Rhino / Mouser Dark Gray
    [96, 162, 48],   // 24: 'V' Olive Cargo / Sewer Slime Green
    [142, 84, 54],   // 25: 'H' Warthog Brown
    [208, 46, 180],  // 26: 'P' Punk Magenta / Shredder Cape
    [56, 238, 255],  // 27: 'C' Electric Laser Cyan
    [174, 58, 44],   // 28: 'b' NYC Brick Red
    [98, 32, 28],    // 29: 'd' Dark Brick Mortar
    [66, 70, 86],    // 30: 'u' Urban Asphalt Slate
    [114, 98, 158],  // 31: 'v' Technodrome Violet Steel
];

/// Returns `(primary_rgb, shade_rgb)` for each of the 4 playable Turtles:
/// 0 = Leonardo (Blue), 1 = Michelangelo (Orange), 2 = Donatello (Purple), 3 = Raphael (Red).
pub const fn turtle_bandana_colors(turtle_idx: usize) -> ([u8; 3], [u8; 3]) {
    match turtle_idx % 4 {
        0 => ([32, 136, 255], [16, 72, 180]),  // Leonardo — Blue
        1 => ([255, 140, 20], [186, 76, 8]),   // Michelangelo — Orange
        2 => ([180, 68, 250], [108, 32, 168]), // Donatello — Purple
        _ => ([240, 38, 46], [156, 16, 24]),   // Raphael — Red
    }
}

/// Returns `(primary_rgb, shade_rgb)` for Foot Clan soldier variants:
/// 0 = Purple Melee Brawler, 1 = Blue Shuriken/Knife Thrower, 2 = Yellow Spear/Boomerang Trooper, 3 = Crimson Elite.
pub const fn foot_clan_colors(variant: usize) -> ([u8; 3], [u8; 3]) {
    match variant % 4 {
        0 => ([168, 56, 228], [96, 26, 148]),  // Purple Melee Brawler
        1 => ([44, 130, 246], [22, 68, 160]),  // Blue Shuriken Thrower
        2 => ([246, 200, 36], [174, 124, 14]), // Yellow Boomerang/Spear Trooper
        _ => ([228, 48, 60], [146, 20, 30]),   // Crimson Elite
    }
}

/// Maps an ASCII art character in an embedded sprite row to a `MASTER_PALETTE` index (`0..32`).
#[inline]
pub const fn ascii_color_idx(b: u8) -> u8 {
    match b {
        b'.' | b' ' => 0,
        b'#' => 1,
        b'W' => 2,
        b'G' => 3,
        b'g' => 4,
        b'L' => 5,
        b'Y' => 6,
        b'B' => 7,
        b'M' => 8,
        b'm' => 9,
        b'T' => 10,
        b'S' => 11,
        b's' => 12,
        b'F' => 13,
        b'f' => 14,
        b'D' => 15,
        b'E' => 16,
        b'R' => 17,
        b'O' => 18,
        b'Z' => 19,
        b'K' => 20,
        b'k' => 21,
        b'A' => 22,
        b'a' => 23,
        b'V' => 24,
        b'H' => 25,
        b'P' => 26,
        b'C' => 27,
        b'b' => 28,
        b'd' => 29,
        b'u' => 30,
        b'v' => 31,
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AsciiSprite {
    pub w: usize,
    pub h: usize,
    pub rows: &'static [&'static str],
}

// ============================================================================
// HUD TURTLE PORTRAIT (16x14)
// ============================================================================
pub const SPR_HUD_PORTRAIT: AsciiSprite = AsciiSprite {
    w: 16,
    h: 14,
    rows: &[
        "....########....",
        "..##LLLLGGGG##..",
        ".#LLGGGGGGGGgg#.",
        "#MMMMMMMMMMMMmm#",
        "#MMWW#MMMMWW#mm#",
        "#MMWW#MMMMWW#mm#",
        "#MMMMMMMMMMMMmm#",
        "#GGGGGGGGGGGGgg#",
        "#GG#WWWWWWWW#gg#",
        ".#G##WWWWWW##g#.",
        "..#GGGGGGGGgg#..",
        "...##GGGGgg##...",
        "....#YYYYYY#....",
        ".....######.....",
    ],
};

// ============================================================================
// PLAYABLE TURTLE SPRITES (IDLE, WALK, JUMP KICK, HURT, WEAPON ATTACKS, SPECIAL)
// ============================================================================
pub const SPR_TURTLE_IDLE_0: AsciiSprite = AsciiSprite {
    w: 24,
    h: 28,
    rows: &[
        "........######..........",
        "......##LLGGGG##........",
        ".....#LLGGGGGGgg#.......",
        "..###MMMMMMMMMMMM#......",
        ".#mMmMMMMMWW#MWW#M#.....",
        "#mm..#MMMMMMMMMMMM#.....",
        ".....#GGGGGGGGGGgg#.....",
        "......#GG#WWWW#gg#......",
        ".......##GGGGGG##.......",
        ".....####YYYYYY####.....",
        "....#BBB#YYYYYY#GGG#....",
        "...#BBBB#YYYYYY#GGGG#...",
        "...#BBBB#YYYYYY#MMGG#...",
        "...#BBBB#BBBBBB##GGG#...",
        "....#BBB#BBYYBB#.##.....",
        "....#GGG#YYYYYY#........",
        "...#MMGG########........",
        "...#GGGG##GGGGGG#.......",
        "....####.#GGGGGGG#......",
        "........#GGGG##GGG#.....",
        ".......#MMGG#..#MMG#....",
        ".......#mmm#...#mmm#....",
        "......#GGGG#...#GGGG#...",
        "......#GGGG#...#GGGG#...",
        ".....#GGggG#...#GGggG#..",
        ".....#GG#GG#...#GG#GG#..",
        ".....#######...#######..",
        "........................",
    ],
};

pub const SPR_TURTLE_IDLE_1: AsciiSprite = AsciiSprite {
    w: 24,
    h: 28,
    rows: &[
        "........................",
        "........######..........",
        "......##LLGGGG##........",
        "...###LLGGGGGGgg#.......",
        "..#mMmMMMMMMMMMMM#......",
        ".#mm..#MMMWW#MWW#M#.....",
        "......#MMMMMMMMMMM#.....",
        "......#GGGGGGGGGgg#.....",
        ".......#G#WWWW#gg#......",
        ".....####YYYYYY####.....",
        "....#BBB#YYYYYY#GGG#....",
        "...#BBBB#YYYYYY#GGGG#...",
        "...#BBBB#YYYYYY#MMGG#...",
        "...#BBBB#BBBBBB#GGGG#...",
        "....#BBB#BBYYBB#.###....",
        "....#GGG#YYYYYY#........",
        "...#MMGG########........",
        "...#GGGG##GGGGGG#.......",
        "....####.#GGGGGGG#......",
        "........#GGGG##GGG#.....",
        ".......#MMGG#..#MMG#....",
        ".......#mmm#...#mmm#....",
        "......#GGGG#...#GGGG#...",
        "......#GGGG#...#GGGG#...",
        ".....#GGggG#...#GGggG#..",
        ".....#GG#GG#...#GG#GG#..",
        ".....#######...#######..",
        "........................",
    ],
};

pub const SPR_TURTLE_WALK_0: AsciiSprite = AsciiSprite {
    w: 24,
    h: 28,
    rows: &[
        "........######..........",
        "......##LLGGGG##........",
        "..####LLGGGGGGgg#.......",
        ".#mMmmMMMMMMMMMMM#......",
        "#mm...#MMMWW#MWW#M#.....",
        "......#MMMMMMMMMMM#.....",
        "......#GGGGGGGGGgg#.....",
        ".......#GG#WWW#gg#......",
        ".....####YYYYYY####.....",
        "....#BBB#YYYYYY#GGG#....",
        "...#BBBB#YYYYYY#MMGG#...",
        "...#BBBB#YYYYYY#GGGG#...",
        "...#BBBB#BBBBBB##GGG#...",
        "....#BBB#BBYYBB#..##....",
        ".....###.######.........",
        ".......##GGGGGG##.......",
        "......#GGGG##GGGG#......",
        ".....#MMGG#..#MMGG#.....",
        ".....#mmm#....#mmm#.....",
        "....#GGGG#.....#GGGG#...",
        "...#GGGG#.......#GGGG#..",
        "...#GGgG#.......#GGgG#..",
        "..#GG#GG#........#####..",
        "..#######...............",
        "........................",
        "........................",
        "........................",
        "........................",
    ],
};

pub const SPR_TURTLE_WALK_1: AsciiSprite = AsciiSprite {
    w: 24,
    h: 28,
    rows: &[
        "........######..........",
        "......##LLGGGG##........",
        "...###LLGGGGGGgg#.......",
        "..#mmmMMMMMMMMMMM#......",
        "......#MMMWW#MWW#M#.....",
        "......#MMMMMMMMMMM#.....",
        "......#GGGGGGGGGgg#.....",
        ".......#GG#WWW#gg#......",
        ".....####YYYYYY####.....",
        "....#BBB#YYYYYY#GGG#....",
        "...#BBBB#YYYYYY#GGGG#...",
        "...#BBBB#YYYYYY#MMGG#...",
        "...#BBBB#BBBBBB#GGGG#...",
        "....#BBB#BBYYBB##GG#....",
        "....#GGG########.##.....",
        "....#MMG##GGGG#.........",
        ".....###.#GGGG#.........",
        ".........#MMGG#.........",
        ".........#mmmm#.........",
        "........#GGGGGG#........",
        ".......#GGG##GGG#.......",
        ".......#GGG#.#GGG#......",
        ".......#G#G#.#G#G#......",
        ".......#####.#####......",
        "........................",
        "........................",
        "........................",
        "........................",
    ],
};

/// Flying diagonal jump kick (`28x24`).
pub const SPR_TURTLE_JUMP_KICK: AsciiSprite = AsciiSprite {
    w: 28,
    h: 24,
    rows: &[
        "......######................",
        "....##LLGGGG##..............",
        ".###LLGGGGGGgg#.............",
        "#mmmMMMMMMMMMMM#............",
        "....#MMMWW#MWW#M#...........",
        "....#MMMMMMMMMMM#...........",
        "....#GGGGGGGGGgg#...........",
        ".....#GG#WWWW#g#............",
        "...####YYYYYY####...........",
        "..#BBB#YYYYYY#GGG##.........",
        "..#BBB#YYYYYY#MMGGG#........",
        "..#BBB#BBBBBB##GGGG#........",
        "...###.#BBYYBB#.####........",
        ".......########.............",
        "......#GGGGGGGG####.........",
        ".....#MMGG#####GGGG###......",
        "....#GGGG#.....#MMGGGG###...",
        "....#####.......#mmmGGGGG##.",
        ".................###GGGGGGW#",
        "....................#GGGGWW#",
        ".....................######.",
        "............................",
        "............................",
        "............................",
    ],
};

/// Hurt / shell-shock knockback pose (`24x28`).
pub const SPR_TURTLE_HURT: AsciiSprite = AsciiSprite {
    w: 24,
    h: 28,
    rows: &[
        "........................",
        "......######............",
        "....##LLGGGG##..........",
        "...#LLGGGGGGgg#.........",
        "..#MMMMMMMMMMMM#........",
        "..#MMWW##MMWW##M#.......",
        "..#MM#WW#MM#WW#M#.......",
        "..#MMMMMMMMMMMM#........",
        "...#GG######gg#.........",
        "...#GG#WWWW#gg#.........",
        "....###YYYYY###.........",
        "...#BB#YYYYYY#GG#.......",
        "..#BBB#YYYYYY#GGG#......",
        "..#BBB#YYYYYY##MMG#.....",
        "..#BBB#BBBBBB#.#GG#.....",
        "...#BB#YYYYYY#..##......",
        "...####.#####...........",
        "..#GGG#..#GGG#..........",
        ".#MMG#....#MMG#.........",
        ".#GG#......#GGG#........",
        "..##........#GG#........",
        "............####........",
        "........................",
        "........................",
        "........................",
        "........................",
        "........................",
        "........................",
    ],
};

/// Leonardo dual katana slash (`36x28`).
pub const SPR_TURTLE_ATK_KATANA_1: AsciiSprite = AsciiSprite {
    w: 36,
    h: 28,
    rows: &[
        "....................######..........",
        "..................##SSSSWW###.......",
        "........######...#SSWWWWWWSSS##.....",
        "......##LLGGGG##..###SSSSSSWWWW#....",
        "..####LLGGGGGGgg#....######SSSSW#...",
        ".#mmmmMMMMMMMMMMM#.........###SSW#..",
        "......#MMMWW#MWW#M#...........#SSW#.",
        "......#MMMMMMMMMMM#.........###SSW#.",
        "......#GGGGGGGGGgg#.....####SSSSSW#.",
        ".......#GG#WWWW#g#...###GGG#WWWWWW#.",
        ".....####YYYYYY######GGGGMM########.",
        "....#BBB#YYYYYY#GGGGGGGGMMG#........",
        "...#BBBB#YYYYYY#YYYY########........",
        "...#BBBB#BBBBBB#BBBB#...............",
        "....#BBB#BBYYBB#YYYY#...............",
        ".....###.############...............",
        ".......##GGGG####GGGG#..............",
        "......#MMGG##....#MMGG#.............",
        "......#mmm#.......#mmm#.............",
        ".....#GGGG#........#GGGG#...........",
        "....#GGGG#..........#GGGG#..........",
        "....#GG#G#..........#GG#G#..........",
        "....######..........######..........",
        "....................................",
        "....................................",
        "....................................",
        "....................................",
        "....................................",
    ],
};

/// Michelangelo rapid nunchuck combo (`36x28`).
pub const SPR_TURTLE_ATK_NUNCHUCK_1: AsciiSprite = AsciiSprite {
    w: 36,
    h: 28,
    rows: &[
        "....................................",
        "........................#####.......",
        "........######........##OOOOO##.....",
        "......##LLGGGG##.....#OOZZZZZOO#....",
        "..####LLGGGGGGgg#...#OZZ#####ZZO#...",
        ".#mmmmMMMMMMMMMMM#..#OZ#TTTTT#ZO#...",
        "......#MMMWW#MWW#M#.#OZ#TkkTT#ZO#...",
        "......#MMMMMMMMMMM#..##.#####S#O#...",
        "......#GGGGGGGGGgg#.........#S#O#...",
        ".......#GG#WWWW#g#...#######S##O#...",
        ".....####YYYYYY######GGGGMM#TTTT#...",
        "....#BBB#YYYYYY#GGGGGGGGMMG#TkkT#...",
        "...#BBBB#YYYYYY#YYYY########TTTT#...",
        "...#BBBB#BBBBBB#BBBB#.......#####...",
        "....#BBB#BBYYBB#YYYY#...............",
        ".....###.############...............",
        ".......##GGGG####GGGG#..............",
        "......#MMGG##....#MMGG#.............",
        "......#mmm#.......#mmm#.............",
        ".....#GGGG#........#GGGG#...........",
        "....#GGGG#..........#GGGG#..........",
        "....#GG#G#..........#GG#G#..........",
        "....######..........######..........",
        "....................................",
        "....................................",
        "....................................",
        "....................................",
        "....................................",
    ],
};

/// Donatello long-reach bo staff thrust/sweep (`38x28`).
pub const SPR_TURTLE_ATK_BO_1: AsciiSprite = AsciiSprite {
    w: 38,
    h: 28,
    rows: &[
        "......................................",
        "......................................",
        "........######........................",
        "......##LLGGGG##......................",
        "..####LLGGGGGGgg#.....................",
        ".#mmmmMMMMMMMMMMM#....................",
        "......#MMMWW#MWW#M#...................",
        "......#MMMMMMMMMMM#...................",
        "......#GGGGGGGGGgg#...................",
        ".......#GG#WWWW#g#....................",
        ".....####YYYYYY#####..................",
        ".####TTTTTTTTTTTTTTT##################",
        "#TTTTkkkkkkkkWWWkkkkkkkkTTTTTTTTTTTTW#",
        ".####BBBBBBBBBBB####GGGGMMGG##########",
        "....#BBB#BBYYBB#YYYY########..........",
        ".....###.############.................",
        ".......##GGGG####GGGG#................",
        "......#MMGG##....#MMGG#...............",
        "......#mmm#.......#mmm#...............",
        ".....#GGGG#........#GGGG#.............",
        "....#GGGG#..........#GGGG#............",
        "....#GG#G#..........#GG#G#............",
        "....######..........######............",
        "......................................",
        "......................................",
        "......................................",
        "......................................",
        "......................................",
    ],
};

/// Raphael twin sai strike (`34x28`).
pub const SPR_TURTLE_ATK_SAI_1: AsciiSprite = AsciiSprite {
    w: 34,
    h: 28,
    rows: &[
        "..................................",
        "..................................",
        "........######....................",
        "......##LLGGGG##..................",
        "..####LLGGGGGGgg#.................",
        ".#mmmmMMMMMMMMMMM#................",
        "......#MMMWW#MWW#M#...............",
        "......#MMMMMMMMMMM#.....####......",
        "......#GGGGGGGGGgg#....#SSWW##....",
        ".......#GG#WWWW#g#...##SS####.....",
        ".....####YYYYYY######GG#SWWWWW###.",
        "....#BBB#YYYYYY#GGGGMMG#SSSSSSSSW#",
        "...#BBBB#YYYYYY#YYYY####SS####....",
        "...#BBBB#BBBBBB#BBBB#...#SSWW#....",
        "....#BBB#BBYYBB#YYYY#....####.....",
        ".....###.############.............",
        ".......##GGGG####GGGG#............",
        "......#MMGG##....#MMGG#...........",
        "......#mmm#.......#mmm#...........",
        ".....#GGGG#........#GGGG#.........",
        "....#GGGG#..........#GGGG#........",
        "....#GG#G#..........#GG#G#........",
        "....######..........######........",
        "..................................",
        "..................................",
        "..................................",
        "..................................",
        "..................................",
    ],
};

/// Special Power Slash / 360 Spin Attack (`34x28`).
pub const SPR_TURTLE_SPECIAL: AsciiSprite = AsciiSprite {
    w: 34,
    h: 28,
    rows: &[
        "..........##############..........",
        ".......###CCCCCCCCCCCCCC###.......",
        ".....##CCWWWWWWWWWWWWWWWWCC##.....",
        "...##CCWW####LLGGGG####WWWWCC##...",
        "..#CCWW##...#MMMMMM#...##WWWWCC#..",
        ".#CCW##.....#MWW#WW#.....##WWWCC#.",
        "#CCW#.......#GGGGGG#.......#WWWCC#",
        "#CW#......###YYYYYY###......#WWWC#",
        "#CW#....##BBBYYYYYYBBB##....#WWWC#",
        "#CW#.###SSSSSYYYYYYSSSSS###.#WWWC#",
        "#CCW#WWWWWWWWBBBBBBWWWWWWWW#WWWCC#",
        ".#CCW###SSSSSBBYYBBSSSSS###WWWCC#.",
        "..#CCWW###...######...###WWWWCC#..",
        "...##CCWWW###GGGGGG###WWWWWCC##...",
        ".....##CCCCCC#GGGG#CCCCCCCC##.....",
        ".......######GGGGGG######.........",
        "...........#MMG##GMM#.............",
        "..........#GGG#..#GGG#............",
        "..........####....####............",
        "..................................",
        "..................................",
        "..................................",
        "..................................",
        "..................................",
        "..................................",
        "..................................",
        "..................................",
        "..................................",
    ],
};

// ============================================================================
// FOOT CLAN SOLDIERS & MOUSERS
// ============================================================================
pub const SPR_FOOT_WALK_0: AsciiSprite = AsciiSprite {
    w: 22,
    h: 28,
    rows: &[
        ".......#######........",
        ".....##FFFFFFF##......",
        "....#FFFFRRFFFFf#.....",
        "....#FFFFRRFFFFf#.....",
        "....#DDDDDDDDDDD#.....",
        "....#DDEEE#EEE#D#.....",
        "....#DDDDDDDDDDD#.....",
        ".....#FFFFFFFFf#......",
        "......#########.......",
        "....##FFFFFFFFF##.....",
        "...#FFfFFFFFFFfFF#....",
        "..#FFF#FFFFFFF#FFF#...",
        "..#DD##FFFFFFF##DD#...",
        "..###.#DDDDDDD#.###...",
        "......#DDD#DDD#.......",
        ".....#FFFFFFFFf#......",
        "....#FFFF###FFFF#.....",
        "....#FFF#...#FFF#.....",
        "...#DDDF#...#FDDD#....",
        "...#DDD#.....#DDD#....",
        "..#FFf#.......#FFf#...",
        "..#FFf#.......#FFf#...",
        ".#DDDD#.......#DDDD#..",
        ".######.......######..",
        "......................",
        "......................",
        "......................",
        "......................",
    ],
};

pub const SPR_FOOT_WALK_1: AsciiSprite = AsciiSprite {
    w: 22,
    h: 28,
    rows: &[
        ".......#######........",
        ".....##FFFFFFF##......",
        "....#FFFFRRFFFFf#.....",
        "....#FFFFRRFFFFf#.....",
        "....#DDDDDDDDDDD#.....",
        "....#DDEEE#EEE#D#.....",
        "....#DDDDDDDDDDD#.....",
        ".....#FFFFFFFFf#......",
        "......#########.......",
        "....##FFFFFFFFF##.....",
        "...#FFfFFFFFFFfFF#....",
        "...#FF#FFFFFFF#FF#....",
        "...#DD#DDDDDDD#DD#....",
        "....##.#DD#DD#.##.....",
        "......#FFFFFFFf#......",
        "......#FFF##FFF#......",
        "......#FFF#.#FFF#.....",
        ".....#DDDD#.#DDDD#....",
        ".....#DDD#...#DDD#....",
        ".....#FFf#...#FFf#....",
        ".....#DDD#...#DDD#....",
        ".....#####...#####....",
        "......................",
        "......................",
        "......................",
        "......................",
        "......................",
        "......................",
    ],
};

pub const SPR_FOOT_ATTACK: AsciiSprite = AsciiSprite {
    w: 28,
    h: 28,
    rows: &[
        ".......#######..............",
        ".....##FFFFFFF##............",
        "....#FFFFRRFFFFf#...........",
        "....#DDDDDDDDDDD#...........",
        "....#DDEEE#EEE#D#...........",
        "....#DDDDDDDDDDD#...........",
        ".....#FFFFFFFFf#............",
        "......#########.............",
        "...###FFFFFFFFF#######......",
        "..#FFF#FFFFFFF#FFFFFFD###...",
        "..#DD##FFFFFFF#####SSWWWW##.",
        "..###.#DDDDDDD#....##SSSSWW#",
        "......#FFFFFFFF#.....######.",
        ".....#FFFF##FFFF#...........",
        "....#FFF#....#FFF#..........",
        "...#DDDD#.....#DDDD#........",
        "...#FFf#.......#FFf#........",
        "..#DDDD#........#DDDD#......",
        "..######........######......",
        "............................",
        "............................",
        "............................",
        "............................",
        "............................",
        "............................",
        "............................",
        "............................",
        "............................",
    ],
};

pub const SPR_FOOT_HURT: AsciiSprite = AsciiSprite {
    w: 22,
    h: 28,
    rows: &[
        "......................",
        ".....#######..........",
        "...##FFFFFFF##........",
        "..#FFFFRRFFFFf#.......",
        "..#DDDDDDDDDDD#.......",
        "..#DD#E##D#E##D#......",
        "..#DDDDDDDDDDD#.......",
        "...#FFFFFFFFf#........",
        "....#########.........",
        "..##FFFFFFFFF##.......",
        ".#FF##FFFFFFF##FF#....",
        ".#DD#.#FFFFFf#.#DD#...",
        "..##..#DDDDDD#..##....",
        ".....#FFFFFFFF#.......",
        "....#FFF#..#FFF#......",
        "...#DDD#....#DDD#.....",
        "...#FF#......#FF#.....",
        "..#DDD#.......###.....",
        "..#####...............",
        "......................",
        "......................",
        "......................",
        "......................",
        "......................",
        "......................",
        "......................",
        "......................",
        "......................",
    ],
};

pub const SPR_MOUSER_0: AsciiSprite = AsciiSprite {
    w: 16,
    h: 16,
    rows: &[
        "....#######.....",
        "..##AAAAAAA##...",
        ".#AAWWWWWWWAA#..",
        ".#AARRRRRRRAA#..",
        ".#AAAAAAAAAAAa#.",
        ".#AA#W#W#W#WWa#.",
        "..############..",
        "...#aaaaaaa#....",
        "..#AA#aaa#AA#...",
        "..#aa#...#aa#...",
        "..#AA#...#AA#...",
        ".#aaa#...#aaa#..",
        ".#AAA#...#AAA#..",
        "#aaaa#...#aaaa#.",
        "######...######.",
        "................",
    ],
};

pub const SPR_MOUSER_1: AsciiSprite = AsciiSprite {
    w: 16,
    h: 16,
    rows: &[
        "...#######......",
        ".##AAAAAAA##....",
        "#AAWWWWWWWAA#...",
        "#AAAARRRRRRAA#..",
        "#AAAA#W#W#W#W#..",
        ".#####.......#..",
        "..#aa##W#W#W##..",
        "..#aaaaaaaaaa#..",
        "..#AA#aaaa#AA#..",
        "..#aa#....#aa#..",
        ".#AAA#....#AAA#.",
        ".#aaa#....#aaa#.",
        "#aaaa#....#aaaa#",
        "######....######",
        "................",
        "................",
    ],
};

// ============================================================================
// 4 STAGE BOSSES (ROCKSTEADY, BEBOP, BAXTER STOCKMAN, SHREDDER)
// ============================================================================
/// Stage 1 Boss: ROCKSTEADY (Mutant Rhino, 32x36)
pub const SPR_BOSS_ROCKSTEADY: AsciiSprite = AsciiSprite {
    w: 32,
    h: 36,
    rows: &[
        "..........#######...............",
        "........##AAAAAAA##....###......",
        ".......#AAaAAAAAAAA#..#WWW#.....",
        "......#AAAAAAAAAAAA###WWWW#.....",
        "......#AAAAWW#AAWW#AAAWWWW#.....",
        "......#AAAAWW#AAWW#AAAAAAW#.....",
        "......#AAAAAAAAAAAAAAAAAA#......",
        ".......#aaaa########aaaa#.......",
        ".....###ZZZZZZZZZZZZZZZZ###.....",
        "...##AAAZZZZZZZZZZZZZZZZAAA##...",
        "..#AAAAaZZZZZZZZZZZZZZZZAAAAa#..",
        ".#AAAAA#ZZZZZZZZZZZZZZZZ#AAAAa#.",
        ".#AAAAA#ZZZZZZZZZZZZZZZZ#SSSSS#.",
        ".#aaaa##BBBBBBBBBBBBBBBB#SSSSWW#",
        "..####..#BBBBEEEEEBBBBB#.######.",
        ".......#VVVVVVVVVVVVVVVV#.......",
        "......#VVVVVVVV##VVVVVVVV#......",
        ".....#VVVVVVVV#..#VVVVVVVV#.....",
        ".....#VVVVVVV#....#VVVVVVV#.....",
        "....#VVVVVVV#......#VVVVVVV#....",
        "....#DDDDDDD#......#DDDDDDD#....",
        "....#DDDDDDD#......#DDDDDDD#....",
        "...#DDDDDDDD#......#DDDDDDDD#...",
        "...#DDssssDD#......#DDssssDD#...",
        "...##########......##########...",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
    ],
};

/// Stage 2 Boss: BEBOP (Mutant Warthog, 32x36)
pub const SPR_BOSS_BEBOP: AsciiSprite = AsciiSprite {
    w: 32,
    h: 36,
    rows: &[
        "...........######...............",
        ".........##PPPPPP##.............",
        "........#PPPPPPPPPP#............",
        "........###HHHHHH###............",
        ".......#HHHHHHHHHHHH#...........",
        "......#HHHCCCCCCCCCCCH##........",
        "......#HHHCCCCCCCCCCCHHH#.......",
        "......#HHHHHHHHHHHHHHHHHH#......",
        "......#HHHH##HHHHWW##HHHH#......",
        ".......#HHHWW######WWkkk#.......",
        ".....###PPPP########PPPP###.....",
        "...##SSSPPPPkkkkkkkkPPPPSSS##...",
        "..#SSSS#PPPPkkkkkkkkPPPP#SSSS#..",
        ".#HHHHH#PPPPkkkkkkkkPPPP#HHHHH#.",
        ".#HHHHH#PPPP########PPPP#DDDDCC#",
        "..#####.#BBBBBBBBBBBBBB#.######.",
        ".......#uuuuuuuuuuuuuuuu#.......",
        "......#uuuuuuu####uuuuuuu#......",
        ".....#uuuuuuu#....#uuuuuuu#.....",
        ".....#uuuuuu#......#uuuuuu#.....",
        "....#RRRRRRR#......#RRRRRRR#....",
        "....#RRRRRRR#......#RRRRRRR#....",
        "...#RRRRWWWR#......#RRRRWWWR#...",
        "...##########......##########...",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
    ],
};

/// Stage 3 Boss: BAXTER STOCKMAN (Hovering Fly Pod / Mutant Fly, 32x34)
pub const SPR_BOSS_BAXTER: AsciiSprite = AsciiSprite {
    w: 32,
    h: 34,
    rows: &[
        "..#######..............#######..",
        ".#CCCCCCC##..........##CCCCCCC#.",
        "#CCWWWWWWCC##......##CCWWWWWWCC#",
        "#CCWWWWWWWWCC######CCWWWWWWWWCC#",
        ".#CCCCWWWWCCCC####CCCCWWWWCCCC#.",
        "..####CCCCCCCC#GG#CCCCCCCC####..",
        "......#####GGG#RR#GGG#####......",
        ".........#GGGRRRRRRGGG#.........",
        "........#GGRRRW##RRRWGG#........",
        "........#GGRRRRRRRRRRGG#........",
        ".........##GGGGGGGGGG##.........",
        "......#####SSSSSSSSSS#####......",
        "....##SSSSsvvvvvvvvvvsSSSS##....",
        "...#SSSSvvvvvvvvvvvvvvvvSSSS#...",
        "..#SSSvEEEvvvvvvvvvvvEEEvsSSS#..",
        "..#SSSvvvvv##########vvvvvSSS#..",
        "...#SSSSSSS#CCCCCCCC#SSSSSSS#...",
        "....#######..######..#######....",
        ".......#ss#..........#ss#.......",
        "......#ss#............#ss#......",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
    ],
};

/// Stage 4 Final Boss: SHREDDER (Armored Arch-Nemesis, 32x36)
pub const SPR_BOSS_SHREDDER: AsciiSprite = AsciiSprite {
    w: 32,
    h: 36,
    rows: &[
        ".............##..##.............",
        "...........##SS##SS##...........",
        ".........##SSSSWWSSSS##.........",
        "........#SSSSSSWWSSSSSS#........",
        "........#SS##########SS#........",
        "........#S#DDEEE#EEED#S#........",
        "........#S#SSSSSSSSSS#S#........",
        ".........##SSSSSSSSSS##.........",
        "....###..###PPPPPPPP###..###....",
        "..##SSS##PPPPPPPPPPPPPP##SSS##..",
        ".#SSWWSSS#PPPPDDDDPPPP#SSSWWSS#.",
        "..####PPPP#DDDDDDDDDD#PPPP####..",
        "...#PPPPPP#DDDDDDDDDD#PPPPPP#...",
        "..#PPPPPPP#SSSSSSSSSS#KKKSSSS###",
        "..#PPPPPP##DDDDDDDDDD##KKSSWWWW#",
        ".#PPPPPP#.#DDDDDDDDDD#..##SSSSW#",
        ".#PPPPP#..#DDDD##DDDD#....#####.",
        ".#PPPP#..#DDDD#..#DDDD#.........",
        "..####..#SSSSS#..#SSSSS#........",
        "........#SSWSS#..#SSWSS#........",
        ".......#DDDDDD#..#DDDDDD#.......",
        ".......#SSSSSS#..#SSSSSS#.......",
        "......#SSWWWW#....#SSWWWW#......",
        "......########....########......",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
        "................................",
    ],
};

// ============================================================================
// PICKUPS, PROPS, AND PROJECTILES
// ============================================================================
pub const SPR_PIZZA_BOX: AsciiSprite = AsciiSprite {
    w: 18,
    h: 12,
    rows: &[
        "...############...",
        "..#WWWWWWWWWWWW#..",
        ".#WWRRWWWWWRRWWW#.",
        ".################.",
        "#KKKKKKKKKKKKKKKK#",
        "#KZZZZRRRRZZZZRRK#",
        "#KZZRRZZZZZZRRZZK#",
        "#KZZZZZZRRZZZZZZK#",
        "#KKKKKKKKKKKKKKKK#",
        ".#WWWWWWWWWWWWWW#.",
        "..##############..",
        "..................",
    ],
};

pub const SPR_BARREL: AsciiSprite = AsciiSprite {
    w: 16,
    h: 20,
    rows: &[
        "..############..",
        ".#SSSSSSSSSSSS#.",
        "#SSaaaaaaaaaaSS#",
        "################",
        "#OOORRRRRRRROOO#",
        "#OORRRRRRRRRROO#",
        "#OORRR#EE#RRROO#",
        "#OORR#EEEE#RROO#",
        "################",
        "#OOORRRRRRRROOO#",
        "#OORRRRRRRRRROO#",
        "#OORRRRRRRRRROO#",
        "################",
        "#OOORRRRRRRROOO#",
        "#OORRRRRRRRRROO#",
        "#SSaaaaaaaaaaSS#",
        ".#SSSSSSSSSSSS#.",
        "..############..",
        "................",
        "................",
    ],
};

pub const SPR_HYDRANT: AsciiSprite = AsciiSprite {
    w: 12,
    h: 18,
    rows: &[
        "....####....",
        "...#SSSS#...",
        "..#RRRRRR#..",
        ".##########.",
        "#SSRRRRRRSS#",
        "#SSRRRRRRSS#",
        ".##RRRRRR##.",
        "..#RRRRRR#..",
        "..#RRWWWR#..",
        "..#RRRRRR#..",
        "..#RRRRRR#..",
        ".#RRRRRRRR#.",
        ".##########.",
        "#RRRRRRRRRR#",
        "############",
        "............",
        "............",
        "............",
    ],
};

pub const SPR_SHURIKEN: AsciiSprite = AsciiSprite {
    w: 8,
    h: 8,
    rows: &[
        "...##...",
        "...#W#..",
        "###SW###",
        "#WWS#SW#",
        "#WS#SWW#",
        "###WS###",
        "..#W#...",
        "...##...",
    ],
};

pub const SPR_BOOMERANG: AsciiSprite = AsciiSprite {
    w: 10,
    h: 8,
    rows: &[
        "..######..",
        ".#EEEEEE#.",
        "#EE####EE#",
        "#EW#..#EE#",
        ".##....#E#",
        ".......#E#",
        "........##",
        "..........",
    ],
};

pub const SPR_LASER_BOLT: AsciiSprite = AsciiSprite {
    w: 12,
    h: 5,
    rows: &[
        "..########..",
        ".#CCCCCCCC#.",
        "#CCWWWWWWWC#",
        ".#CCCCCCCC#.",
        "..########..",
    ],
};

pub const SPR_FIREBALL: AsciiSprite = AsciiSprite {
    w: 10,
    h: 12,
    rows: &[
        "....##....",
        "...#RR#...",
        "..#ROOR#..",
        "..#ROOR#..",
        ".#ROEEOR#.",
        ".#ROEEOR#.",
        "#ROEEEEOR#",
        "#ROEWWEEO#",
        ".#OEEEEO#.",
        "..#OOOO#..",
        "...####...",
        "..........",
    ],
};

/// Crisp 5x7 1bpp arcade font (each row uses top 5 bits `0x80..0x08`).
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
        '!' => [0x20, 0x20, 0x20, 0x20, 0x20, 0x00, 0x20],
        '?' => [0x70, 0x88, 0x08, 0x30, 0x20, 0x00, 0x20],
        ':' => [0x00, 0x20, 0x20, 0x00, 0x20, 0x20, 0x00],
        '-' => [0x00, 0x00, 0x00, 0xF8, 0x00, 0x00, 0x00],
        '/' => [0x08, 0x10, 0x20, 0x20, 0x40, 0x80, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x30, 0x30],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x20, 0x20, 0x40],
        '\'' => [0x20, 0x20, 0x40, 0x00, 0x00, 0x00, 0x00],
        '(' => [0x10, 0x20, 0x40, 0x40, 0x40, 0x20, 0x10],
        ')' => [0x40, 0x20, 0x10, 0x10, 0x10, 0x20, 0x40],
        '+' => [0x00, 0x20, 0x20, 0xF8, 0x20, 0x20, 0x00],
        '>' => [0x80, 0x40, 0x20, 0x10, 0x20, 0x40, 0x80],
        '<' => [0x10, 0x20, 0x40, 0x80, 0x40, 0x20, 0x10],
        '%' => [0xC8, 0xC8, 0x10, 0x20, 0x40, 0x98, 0x98],
        _ => [0x00; 7],
    }
}
