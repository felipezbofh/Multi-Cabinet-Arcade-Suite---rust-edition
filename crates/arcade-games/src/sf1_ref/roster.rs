//! The twelve fighters. All original characters.

use super::canvas::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hair {
    Short,
    Ponytail,
    Spiky,
    Bald,
    Mohawk,
    Hood,
    Long,
    Cap,
    Bun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outfit {
    Gi,
    Monk,
    Ninja,
    Brawler,
    Tactical,
    Boxer,
    KungFu,
    MuayThai,
    Casual,
}

pub struct Look {
    pub name: &'static str,
    pub skin: Rgb,
    pub hair: Rgb,
    pub style: Hair,
    pub outfit: Outfit,
    pub eye: Rgb,
    pub headband: bool,
    pub scar: bool,
    pub top: Rgb,
    pub legs: Rgb,
    /// Belt, gloves and footwear.
    pub trim: Rgb,
    pub sleeves: bool,
    pub shorts: bool,
    pub beard: bool,
    /// Thickness of body and limbs.
    pub bulk: f32,
    /// Height.
    pub tall: f32,
}

macro_rules! look {
    ($name:literal, $skin:expr, $hair:expr, $style:ident, $outfit:ident, $eye:expr, $hb:literal, $scar:literal,
     $top:expr, $legs:expr, $trim:expr, $sleeves:literal, $shorts:literal, $beard:literal, $bulk:literal, $tall:literal) => {
        Look {
            name: $name, skin: $skin, hair: $hair, style: Hair::$style, outfit: Outfit::$outfit,
            eye: $eye, headband: $hb, scar: $scar, top: $top, legs: $legs, trim: $trim,
            sleeves: $sleeves, shorts: $shorts, beard: $beard, bulk: $bulk, tall: $tall,
        }
    };
}

const FAIR: Rgb = [236, 188, 148];
const TAN: Rgb = [212, 150, 102];
const BROWN: Rgb = [164, 108, 72];
const DARK: Rgb = [112, 72, 50];

pub const ROSTER: [Look; 12] = [
    look!("KAI",    TAN,   [26, 22, 36],    Ponytail, Gi,       [136, 86, 44],   true,  false, [34, 156, 158],  [42, 50, 82],    [244, 198, 56],  false, false, false, 1.0,  1.0),
    look!("DARIO",  BROWN, [24, 18, 18],    Spiky,    Brawler,  [96, 62, 38],    false, false, [236, 114, 34],  [58, 62, 74],    [240, 240, 232], true,  false, false, 1.05, 1.0),
    look!("BONZEN", FAIR,  [90, 80, 70],    Bald,     Monk,     [78, 58, 42],    false, false, [186, 128, 42],  [124, 78, 36],   [198, 44, 42],   false, false, false, 1.1,  0.98),
    look!("KAGE",   FAIR,  [48, 36, 78],    Hood,     Ninja,    [118, 232, 255], false, false, [66, 52, 114],   [44, 38, 76],    [186, 192, 212], true,  false, false, 0.94, 0.99),
    look!("DUKE",   FAIR,  [192, 98, 38],   Cap,      Tactical, [72, 134, 186],  false, false, [68, 102, 58],   [76, 98, 144],   [128, 78, 42],   false, false, true,  1.14, 1.04),
    look!("TANK",   DARK,  [20, 16, 14],    Mohawk,   Boxer,    [86, 54, 32],    false, false, [224, 224, 220], [44, 48, 58],    [224, 48, 42],   false, false, false, 1.32, 1.08),
    look!("WEI",    TAN,   [22, 18, 24],    Bun,      KungFu,   [70, 48, 36],    false, false, [196, 38, 52],   [34, 32, 42],    [244, 208, 96],  true,  false, false, 0.92, 0.98),
    look!("SHEN",   FAIR,  [222, 224, 232], Long,     KungFu,   [98, 106, 126],  false, false, [84, 104, 136],  [56, 66, 86],    [206, 178, 106], true,  false, true,  0.9,  0.93),
    look!("BRUTUS", FAIR,  [228, 190, 78],  Short,    Tactical, [82, 142, 188],  false, false, [84, 58, 112],   [38, 38, 48],    [196, 200, 214], false, false, true,  1.28, 1.1),
    look!("REEVE",  FAIR,  [112, 68, 38],   Short,    Brawler,  [68, 126, 178],  false, false, [42, 74, 142],   [204, 194, 166], [192, 46, 52],   true,  false, false, 0.98, 1.05),
    look!("NIRAN",  BROWN, [24, 16, 16],    Short,    MuayThai, [82, 52, 34],    true,  false, BROWN,           [36, 92, 204],   [242, 238, 226], false, true,  false, 0.96, 0.98),
    look!("ARUN",   DARK,  [16, 12, 12],    Bald,     MuayThai, [182, 104, 44],  false, true,  DARK,            [164, 30, 114],  [244, 194, 52],  false, true,  true,  1.18, 1.13),
];
