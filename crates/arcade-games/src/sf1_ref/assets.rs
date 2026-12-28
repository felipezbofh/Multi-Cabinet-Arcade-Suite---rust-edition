#![allow(dead_code, unused_imports, clippy::all)]
//! Decoded Street Fighter graphics cache, tilemap decoders, character pose tables,
//! and custom bitmap font mapping. All data is compiled natively into Rust static arrays.

use crate::sf1_ref::assets_bg::{
    BG_TILES_RLE, PAL_BG_COUNTRIES, PAL_BG_TITLE, PAL_FG_COUNTRIES, PAL_FG_TITLE, PAL_SPRITES,
    PAL_TX, TILEROM_RLE, TITLE_LOGO_CELLS, TITLE_LOGO_COL, TITLE_LOGO_COLS, TITLE_LOGO_ROW,
    TITLE_LOGO_ROWS, TX_TILES_RLE,
};
use crate::sf1_ref::assets_fg::FG_TILES_RLE;
use crate::sf1_ref::assets_spr::SPR_TILES_RLE;

pub const BG_TILE_COUNT: usize = 4096;
pub const FG_TILE_COUNT: usize = 8192;
pub const SPR_TILE_COUNT: usize = 13312;
pub const TX_TILE_COUNT: usize = 1024;
pub const TILEMAP_COLS: usize = 2048;
pub const TILEMAP_ROWS: usize = 16;

/// Decompresses our compact byte-aligned RLE stream into raw bytes.
pub fn rle_decode(rle: &[u8], expected_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(expected_len);
    let mut i = 0;
    while i < rle.len() {
        let ctrl = rle[i];
        i += 1;
        if (ctrl & 0x80) != 0 {
            let run = usize::from(ctrl & 0x7f) + 3;
            if i < rle.len() {
                let val = rle[i];
                i += 1;
                out.resize(out.len() + run, val);
            }
        } else {
            let lit = usize::from(ctrl) + 1;
            let end = (i + lit).min(rle.len());
            out.extend_from_slice(&rle[i..end]);
            i = end;
        }
    }
    debug_assert_eq!(out.len(), expected_len);
    out
}

/// Runtime unpacked arcade graphics cache (zero disk/ROM reads; expanded once in RAM).
pub struct GfxAssets {
    /// 4,096 16x16 BG tiles, unpacked 1 byte per pixel (0..15) -> 4096 * 256 bytes.
    pub bg_tiles: Vec<u8>,
    /// 8,192 16x16 FG tiles, unpacked 1 byte per pixel (0..15, 15 = transparent).
    pub fg_tiles: Vec<u8>,
    /// 13,312 16x16 Sprite tiles (pre-inverted code addressing), 1 byte per pixel (15 = transparent).
    pub spr_tiles: Vec<u8>,
    /// 1,024 8x8 Text/HUD tiles, unpacked 1 byte per pixel (0..3, 3 = transparent).
    pub tx_tiles: Vec<u8>,
    /// 256 KB hardware tilemap table (BG at 0x00000..0x1ffff, FG at 0x20000..0x3ffff).
    pub tilerom: Vec<u8>,
}

impl GfxAssets {
    pub fn new() -> Self {
        let bg_4bpp = rle_decode(BG_TILES_RLE, BG_TILE_COUNT * 128);
        let fg_4bpp = rle_decode(FG_TILES_RLE, FG_TILE_COUNT * 128);
        let spr_4bpp = rle_decode(SPR_TILES_RLE, SPR_TILE_COUNT * 128);
        let tx_2bpp = rle_decode(TX_TILES_RLE, TX_TILE_COUNT * 16);
        let tilerom = rle_decode(TILEROM_RLE, 0x40000);

        Self {
            bg_tiles: unpack_4bpp(&bg_4bpp),
            fg_tiles: unpack_4bpp(&fg_4bpp),
            spr_tiles: unpack_4bpp(&spr_4bpp),
            tx_tiles: unpack_2bpp(&tx_2bpp),
            tilerom,
        }
    }

    #[inline]
    pub fn bg_cell(&self, col: usize, row: usize) -> (u16, u8, u8) {
        let ti = ((col & 2047) << 4) | (row & 15);
        let base = ti << 1;
        let color = self.tilerom[base] & 0x0f;
        let attr = self.tilerom[base + 0x10000];
        let code = (u16::from(self.tilerom[base + 0x10001]) << 8) | u16::from(self.tilerom[base + 1]);
        (code, color, attr)
    }

    #[inline]
    pub fn fg_cell(&self, col: usize, row: usize) -> (u16, u8, u8) {
        let ti = ((col & 2047) << 4) | (row & 15);
        let base = 0x20000 + (ti << 1);
        let color = self.tilerom[base] & 0x0f;
        let attr = self.tilerom[base + 0x10000];
        let code = (u16::from(self.tilerom[base + 0x10001]) << 8) | u16::from(self.tilerom[base + 1]);
        (code, color, attr)
    }
}

impl Default for GfxAssets {
    fn default() -> Self {
        Self::new()
    }
}

fn unpack_4bpp(packed: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(packed.len() * 2);
    for &b in packed {
        out.push(b >> 4);
        out.push(b & 0x0f);
    }
    out
}

fn unpack_2bpp(packed: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(packed.len() * 4);
    for &b in packed {
        out.push((b >> 6) & 0x03);
        out.push((b >> 4) & 0x03);
        out.push((b >> 2) & 0x03);
        out.push(b & 0x03);
    }
    out
}

/// Converts an ASCII character to Street Fighter's 8x8 `gfx4` font tile code.
#[inline]
pub fn char_to_tx_tile(ch: char) -> u16 {
    match ch.to_ascii_uppercase() {
        '0'..='9' => (ch as u16) - ('0' as u16),
        'A'..='Z' => 10 + (ch.to_ascii_uppercase() as u16) - ('A' as u16),
        '!' => 0x26,
        '.' => 0x27,
        ':' => 0x28,
        '\'' => 0x29,
        ',' => 0x2a,
        '-' => 0x2c,
        '/' => 0x25,
        '?' => 0x31,
        ' ' => 0x3c,
        _ => 0x3c,
    }
}

/// Stamps the authentic RLE-decoded "STREET FIGHTER" graphic logo onto a 64x32 TX tilemap.
pub fn stamp_title_logo(tx_vram: &mut [u16; 64 * 32]) {
    for r in 0..TITLE_LOGO_ROWS {
        for c in 0..TITLE_LOGO_COLS {
            let cell = TITLE_LOGO_CELLS[r * TITLE_LOGO_COLS + c];
            let dst = (TITLE_LOGO_ROW + r) * 64 + (TITLE_LOGO_COL + c);
            if dst < tx_vram.len() {
                tx_vram[dst] = cell;
            }
        }
    }
}

/// Palette selector helpers re-exported cleanly for renderer & tests.
pub fn title_palettes() -> (&'static [[[u8; 3]; 16]; 16], &'static [[[u8; 3]; 16]; 16]) {
    (&PAL_BG_TITLE, &PAL_FG_TITLE)
}

pub fn stage_palettes(country_idx: usize) -> (&'static [[[u8; 3]; 16]; 16], &'static [[[u8; 3]; 16]; 16]) {
    let idx = country_idx.min(4);
    (&PAL_BG_COUNTRIES[idx], &PAL_FG_COUNTRIES[idx])
}

pub fn sprite_palettes() -> &'static [[[u8; 3]; 16]; 16] {
    &PAL_SPRITES
}

pub fn tx_palettes() -> &'static [[[u8; 3]; 4]; 16] {
    &PAL_TX
}

/// Rectangular 16x16-tile metasprite pose extracted directly from `gfx3` character sheets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteRect {
    /// Base tile code in `gfx3` (`row * 16 + col`).
    pub base_tile: u16,
    /// Width in 16x16 tiles.
    pub cols: u8,
    /// Height in 16x16 tiles.
    pub rows: u8,
    /// Horizontal pixel anchor adjustment when facing right.
    pub ox: i16,
    /// Vertical pixel anchor adjustment from floor Y.
    pub oy: i16,
}

impl SpriteRect {
    pub const fn new(base_tile: u16, cols: u8, rows: u8) -> Self {
        Self {
            base_tile,
            cols,
            rows,
            ox: 0,
            oy: 0,
        }
    }

    pub const fn with_offset(base_tile: u16, cols: u8, rows: u8, ox: i16, oy: i16) -> Self {
        Self {
            base_tile,
            cols,
            rows,
            ox,
            oy,
        }
    }
}

/// Complete extracted animation pose set for one Street Fighter character.
#[derive(Clone, Copy, Debug)]
pub struct FighterSprites {
    pub name: &'static str,
    pub country: &'static str,
    pub palette: u8,
    /// VS portrait BG scroll X (`0x1b80..0x7880`) and country palette index (`0..=4`).
    pub portrait_bg_scroll: u16,
    pub portrait_pal_bank: usize,
    pub idle: [SpriteRect; 3],
    pub walk: [SpriteRect; 4],
    pub crouch: SpriteRect,
    pub jump_up: SpriteRect,
    pub jump_tuck: [SpriteRect; 2],
    pub block_stand: SpriteRect,
    pub block_crouch: SpriteRect,
    pub punch_light: SpriteRect,
    pub punch_med: SpriteRect,
    pub punch_heavy: SpriteRect,
    pub kick_light: SpriteRect,
    pub kick_med: SpriteRect,
    pub kick_heavy: SpriteRect,
    pub crouch_punch: SpriteRect,
    pub crouch_kick: SpriteRect,
    pub jump_punch: SpriteRect,
    pub jump_kick: SpriteRect,
    pub special_windup: SpriteRect,
    pub special_active: [SpriteRect; 2],
    pub shoryuken: [SpriteRect; 2],
    pub hit_stand: SpriteRect,
    pub hit_air: SpriteRect,
    pub ko_down: SpriteRect,
    pub victory: [SpriteRect; 2],
}

/// All 12 playable/opponent fighters in original 1987 Street Fighter:
/// 0 = Ryu, 1 = Ken, 2 = Retsu, 3 = Geki, 4 = Joe, 5 = Mike,
/// 6 = Lee, 7 = Gen, 8 = Birdie, 9 = Eagle, 10 = Adon, 11 = Sagat.
pub static FIGHTER_SPRITES: [FighterSprites; 12] = [
    // 0: RYU (Palette 0, Tiles 0x0000..0x067f)
    FighterSprites {
        name: "RYU",
        country: "JAPAN",
        palette: 0,
        portrait_bg_scroll: 0x7700,
        portrait_pal_bank: 4,
        idle: [
            SpriteRect::new(0x00c0, 4, 6),
            SpriteRect::new(0x00c4, 4, 6),
            SpriteRect::new(0x0063, 3, 6),
        ],
        walk: [
            SpriteRect::new(0x0000, 3, 6),
            SpriteRect::new(0x0003, 3, 6),
            SpriteRect::new(0x0006, 3, 6),
            SpriteRect::new(0x0009, 3, 6),
        ],
        crouch: SpriteRect::new(0x0120, 3, 4),
        jump_up: SpriteRect::new(0x00cb, 2, 6),
        jump_tuck: [
            SpriteRect::with_offset(0x0129, 3, 3, 0, -24),
            SpriteRect::with_offset(0x0159, 3, 3, 0, -24),
        ],
        block_stand: SpriteRect::new(0x0604, 4, 6),
        block_crouch: SpriteRect::new(0x0160, 3, 4),
        punch_light: SpriteRect::new(0x0220, 4, 6),
        punch_med: SpriteRect::new(0x0224, 5, 6),
        punch_heavy: SpriteRect::new(0x022a, 6, 6),
        kick_light: SpriteRect::new(0x028c, 4, 6),
        kick_med: SpriteRect::new(0x02e0, 6, 6),
        kick_heavy: SpriteRect::new(0x02e6, 6, 6),
        crouch_punch: SpriteRect::new(0x03ea, 5, 4),
        crouch_kick: SpriteRect::new(0x03a0, 6, 4),
        jump_punch: SpriteRect::new(0x01eb, 5, 4),
        jump_kick: SpriteRect::new(0x018a, 6, 6),
        special_windup: SpriteRect::new(0x0426, 4, 6),
        special_active: [
            SpriteRect::new(0x042a, 6, 6),
            SpriteRect::new(0x042a, 6, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x04c0, 3, 8),
            SpriteRect::new(0x048c, 4, 8),
        ],
        hit_stand: SpriteRect::new(0x0420, 4, 6),
        hit_air: SpriteRect::new(0x0480, 4, 4),
        ko_down: SpriteRect::new(0x0484, 7, 2),
        victory: [
            SpriteRect::new(0x0660, 3, 6),
            SpriteRect::new(0x0674, 3, 7),
        ],
    },
    // 1: KEN (Palette 1, Tiles 0x0700..0x0dbf)
    FighterSprites {
        name: "KEN",
        country: "USA",
        palette: 1,
        portrait_bg_scroll: 0x7880,
        portrait_pal_bank: 4,
        idle: [
            SpriteRect::new(0x0704, 4, 6),
            SpriteRect::new(0x0708, 4, 6),
            SpriteRect::new(0x070c, 4, 6),
        ],
        walk: [
            SpriteRect::new(0x0800, 3, 6),
            SpriteRect::new(0x0803, 3, 6),
            SpriteRect::new(0x0806, 3, 6),
            SpriteRect::new(0x0809, 3, 6),
        ],
        crouch: SpriteRect::new(0x0920, 3, 4),
        jump_up: SpriteRect::new(0x08cb, 2, 6),
        jump_tuck: [
            SpriteRect::with_offset(0x0929, 3, 3, 0, -24),
            SpriteRect::with_offset(0x0959, 3, 3, 0, -24),
        ],
        block_stand: SpriteRect::new(0x08c4, 4, 6),
        block_crouch: SpriteRect::new(0x0960, 3, 4),
        punch_light: SpriteRect::new(0x0a20, 4, 6),
        punch_med: SpriteRect::new(0x0a24, 5, 6),
        punch_heavy: SpriteRect::new(0x0a2a, 6, 6),
        kick_light: SpriteRect::new(0x0a8c, 4, 6),
        kick_med: SpriteRect::new(0x0ae0, 6, 6),
        kick_heavy: SpriteRect::new(0x0ae6, 6, 6),
        crouch_punch: SpriteRect::new(0x0bea, 5, 4),
        crouch_kick: SpriteRect::new(0x0ba0, 6, 4),
        jump_punch: SpriteRect::new(0x09eb, 5, 4),
        jump_kick: SpriteRect::new(0x098a, 6, 6),
        special_windup: SpriteRect::new(0x0c26, 4, 6),
        special_active: [
            SpriteRect::new(0x0c2a, 6, 6),
            SpriteRect::new(0x0c2a, 6, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x0cc0, 3, 8),
            SpriteRect::new(0x0c8c, 4, 8),
        ],
        hit_stand: SpriteRect::new(0x0c20, 4, 6),
        hit_air: SpriteRect::new(0x0c80, 4, 4),
        ko_down: SpriteRect::new(0x0c84, 7, 2),
        victory: [
            SpriteRect::new(0x0760, 4, 6),
            SpriteRect::new(0x0774, 3, 7),
        ],
    },
    // 2: RETSU (Stage 1 - Japan, Palette 3, Tiles 0x1000..0x13ff)
    FighterSprites {
        name: "RETSU",
        country: "JAPAN",
        palette: 3,
        portrait_bg_scroll: 0x1b80,
        portrait_pal_bank: 0,
        idle: [
            SpriteRect::new(0x1000, 4, 6),
            SpriteRect::new(0x1004, 4, 6),
            SpriteRect::new(0x1008, 4, 6),
        ],
        walk: [
            SpriteRect::new(0x1000, 4, 6),
            SpriteRect::new(0x1004, 4, 6),
            SpriteRect::new(0x1060, 4, 6),
            SpriteRect::new(0x106d, 3, 6),
        ],
        crouch: SpriteRect::new(0x12a4, 4, 4),
        jump_up: SpriteRect::new(0x112d, 3, 6),
        jump_tuck: [
            SpriteRect::new(0x118c, 4, 6),
            SpriteRect::new(0x112d, 3, 6),
        ],
        block_stand: SpriteRect::new(0x1069, 4, 6),
        block_crouch: SpriteRect::new(0x120c, 4, 4),
        punch_light: SpriteRect::new(0x1320, 5, 6),
        punch_med: SpriteRect::new(0x10ca, 6, 6),
        punch_heavy: SpriteRect::new(0x10ca, 6, 6),
        kick_light: SpriteRect::new(0x10c0, 4, 6),
        kick_med: SpriteRect::new(0x10c4, 6, 6),
        kick_heavy: SpriteRect::new(0x11e0, 6, 6),
        crouch_punch: SpriteRect::new(0x12e0, 4, 4),
        crouch_kick: SpriteRect::new(0x1248, 5, 4),
        jump_punch: SpriteRect::new(0x1184, 4, 6),
        jump_kick: SpriteRect::new(0x1188, 4, 6),
        special_windup: SpriteRect::new(0x1065, 4, 6),
        special_active: [
            SpriteRect::new(0x11e0, 6, 6),
            SpriteRect::new(0x10ca, 6, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x112d, 3, 6),
            SpriteRect::new(0x1184, 4, 6),
        ],
        hit_stand: SpriteRect::new(0x1069, 4, 6),
        hit_air: SpriteRect::new(0x1208, 4, 4),
        ko_down: SpriteRect::new(0x11e9, 7, 2),
        victory: [
            SpriteRect::new(0x1380, 4, 6),
            SpriteRect::new(0x1384, 4, 6),
        ],
    },
    // 3: GEKI (Stage 2 - Japan, Palette 2, Tiles 0x0e00..0x0fff)
    FighterSprites {
        name: "GEKI",
        country: "JAPAN",
        palette: 2,
        portrait_bg_scroll: 0x2500,
        portrait_pal_bank: 0,
        idle: [
            SpriteRect::new(0x0e00, 4, 6),
            SpriteRect::new(0x0e04, 4, 6),
            SpriteRect::new(0x0f00, 4, 6),
        ],
        walk: [
            SpriteRect::new(0x0e00, 4, 6),
            SpriteRect::new(0x0e04, 4, 6),
            SpriteRect::new(0x0e08, 5, 6),
            SpriteRect::new(0x0f04, 4, 6),
        ],
        crouch: SpriteRect::new(0x0fc4, 4, 4),
        jump_up: SpriteRect::new(0x0f08, 4, 6),
        jump_tuck: [
            SpriteRect::new(0x0eac, 4, 4),
            SpriteRect::new(0x0f08, 4, 6),
        ],
        block_stand: SpriteRect::new(0x0f2c, 4, 6),
        block_crouch: SpriteRect::new(0x0fc0, 4, 4),
        punch_light: SpriteRect::new(0x0ea1, 5, 6),
        punch_med: SpriteRect::new(0x0ea6, 6, 6),
        punch_heavy: SpriteRect::new(0x0ea6, 6, 6),
        kick_light: SpriteRect::new(0x0f08, 4, 6),
        kick_med: SpriteRect::new(0x0f60, 6, 6),
        kick_heavy: SpriteRect::new(0x0f60, 6, 6),
        crouch_punch: SpriteRect::new(0x0e64, 5, 4),
        crouch_kick: SpriteRect::new(0x0fca, 6, 4),
        jump_punch: SpriteRect::new(0x0e69, 5, 4),
        jump_kick: SpriteRect::new(0x0eac, 4, 4),
        special_windup: SpriteRect::new(0x0e60, 4, 4),
        special_active: [
            SpriteRect::new(0x0e69, 5, 4),
            SpriteRect::new(0x0ea6, 6, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x0f08, 4, 6),
            SpriteRect::new(0x0eac, 4, 4),
        ],
        hit_stand: SpriteRect::new(0x0f04, 4, 6),
        hit_air: SpriteRect::new(0x0f8a, 5, 4),
        ko_down: SpriteRect::new(0x0f66, 6, 2),
        victory: [
            SpriteRect::new(0x0e00, 4, 6),
            SpriteRect::new(0x0f2c, 4, 6),
        ],
    },
    // 4: JOE (Stage 3 - USA, Palette 5, Tiles 0x1700..0x1aff)
    FighterSprites {
        name: "JOE",
        country: "USA",
        palette: 5,
        portrait_bg_scroll: 0x2e80,
        portrait_pal_bank: 1,
        idle: [
            SpriteRect::new(0x1700, 4, 6),
            SpriteRect::new(0x1704, 4, 6),
            SpriteRect::new(0x1708, 4, 6),
        ],
        walk: [
            SpriteRect::new(0x1700, 4, 6),
            SpriteRect::new(0x1704, 4, 6),
            SpriteRect::new(0x1768, 4, 6),
            SpriteRect::new(0x17cd, 3, 6),
        ],
        crouch: SpriteRect::new(0x177c, 4, 5),
        jump_up: SpriteRect::new(0x1a84, 3, 5),
        jump_tuck: [
            SpriteRect::new(0x1a88, 3, 4),
            SpriteRect::new(0x1944, 5, 6),
        ],
        block_stand: SpriteRect::new(0x1764, 4, 6),
        block_crouch: SpriteRect::new(0x17d0, 4, 5),
        punch_light: SpriteRect::new(0x1760, 4, 6),
        punch_med: SpriteRect::new(0x18e4, 6, 6),
        punch_heavy: SpriteRect::new(0x18ea, 6, 6),
        kick_light: SpriteRect::new(0x1821, 5, 6),
        kick_med: SpriteRect::new(0x1826, 6, 6),
        kick_heavy: SpriteRect::new(0x194a, 6, 6),
        crouch_punch: SpriteRect::new(0x17d4, 4, 5),
        crouch_kick: SpriteRect::new(0x1a10, 6, 5),
        jump_punch: SpriteRect::new(0x1880, 4, 6),
        jump_kick: SpriteRect::new(0x19ac, 4, 6),
        special_windup: SpriteRect::new(0x18e0, 4, 6),
        special_active: [
            SpriteRect::new(0x194a, 6, 6),
            SpriteRect::new(0x18ea, 6, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x1884, 4, 6),
            SpriteRect::new(0x1826, 6, 6),
        ],
        hit_stand: SpriteRect::new(0x1a06, 4, 6),
        hit_air: SpriteRect::new(0x19ac, 4, 6),
        ko_down: SpriteRect::new(0x1a64, 7, 2),
        victory: [
            SpriteRect::new(0x1a70, 4, 7),
            SpriteRect::new(0x1764, 4, 6),
        ],
    },
    // 5: MIKE (Stage 4 - USA, Palette 7, Tiles 0x1400..0x16ff)
    FighterSprites {
        name: "MIKE",
        country: "USA",
        palette: 7,
        portrait_bg_scroll: 0x3800,
        portrait_pal_bank: 1,
        idle: [
            SpriteRect::new(0x1400, 4, 7),
            SpriteRect::new(0x1404, 3, 7),
            SpriteRect::new(0x1407, 3, 7),
        ],
        walk: [
            SpriteRect::new(0x1400, 4, 7),
            SpriteRect::new(0x1476, 4, 7),
            SpriteRect::new(0x147b, 4, 7),
            SpriteRect::new(0x140a, 5, 7),
        ],
        crouch: SpriteRect::new(0x156a, 4, 5),
        jump_up: SpriteRect::new(0x160c, 4, 5),
        jump_tuck: [
            SpriteRect::new(0x1650, 4, 5),
            SpriteRect::new(0x160c, 4, 5),
        ],
        block_stand: SpriteRect::new(0x15e0, 4, 7),
        block_crouch: SpriteRect::new(0x1608, 4, 5),
        punch_light: SpriteRect::new(0x1470, 5, 7),
        punch_med: SpriteRect::new(0x1560, 6, 7),
        punch_heavy: SpriteRect::new(0x14f0, 7, 7),
        kick_light: SpriteRect::new(0x14f8, 5, 7),
        kick_med: SpriteRect::new(0x16a0, 6, 4),
        kick_heavy: SpriteRect::new(0x14f0, 7, 7),
        crouch_punch: SpriteRect::new(0x15aa, 4, 5),
        crouch_kick: SpriteRect::new(0x16a0, 6, 4),
        jump_punch: SpriteRect::new(0x14f8, 5, 7),
        jump_kick: SpriteRect::new(0x1650, 4, 5),
        special_windup: SpriteRect::new(0x14f8, 5, 7),
        special_active: [
            SpriteRect::new(0x14f0, 7, 7),
            SpriteRect::new(0x1560, 6, 7),
        ],
        shoryuken: [
            SpriteRect::new(0x166c, 4, 8),
            SpriteRect::new(0x14f8, 5, 7),
        ],
        hit_stand: SpriteRect::new(0x15e4, 4, 7),
        hit_air: SpriteRect::new(0x160c, 4, 6),
        ko_down: SpriteRect::new(0x15e8, 8, 2),
        victory: [
            SpriteRect::new(0x166c, 4, 8),
            SpriteRect::new(0x1476, 4, 7),
        ],
    },
    // 6: LEE (Stage 5 - China, Palette 6, Tiles 0x1c00..0x1fff)
    FighterSprites {
        name: "LEE",
        country: "CHINA",
        palette: 6,
        portrait_bg_scroll: 0x4180,
        portrait_pal_bank: 2,
        idle: [
            SpriteRect::new(0x1c00, 5, 6),
            SpriteRect::new(0x1c0a, 5, 6),
            SpriteRect::new(0x1c60, 5, 6),
        ],
        walk: [
            SpriteRect::new(0x1c00, 5, 6),
            SpriteRect::new(0x1cc0, 4, 6),
            SpriteRect::new(0x1d28, 4, 6),
            SpriteRect::new(0x1cc8, 4, 6),
        ],
        crouch: SpriteRect::new(0x1c16, 4, 5),
        jump_up: SpriteRect::new(0x1e48, 3, 5),
        jump_tuck: [
            SpriteRect::new(0x1e4c, 3, 5),
            SpriteRect::new(0x1d8d, 3, 6),
        ],
        block_stand: SpriteRect::new(0x1cc8, 4, 6),
        block_crouch: SpriteRect::new(0x1f00, 4, 4),
        punch_light: SpriteRect::new(0x1c66, 7, 6),
        punch_med: SpriteRect::new(0x1cc4, 5, 6),
        punch_heavy: SpriteRect::new(0x1d30, 7, 5),
        kick_light: SpriteRect::new(0x1d80, 5, 6),
        kick_med: SpriteRect::new(0x1d86, 6, 6),
        kick_heavy: SpriteRect::new(0x1de5, 5, 6),
        crouch_punch: SpriteRect::new(0x1eb0, 6, 4),
        crouch_kick: SpriteRect::new(0x1eb8, 7, 5),
        jump_punch: SpriteRect::new(0x1cc4, 5, 6),
        jump_kick: SpriteRect::new(0x1d80, 5, 6),
        special_windup: SpriteRect::new(0x1f40, 5, 6),
        special_active: [
            SpriteRect::new(0x1d30, 7, 5),
            SpriteRect::new(0x1c66, 7, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x1e58, 4, 5),
            SpriteRect::new(0x1d86, 6, 6),
        ],
        hit_stand: SpriteRect::new(0x1fa0, 5, 6),
        hit_air: SpriteRect::new(0x1dfc, 4, 4),
        ko_down: SpriteRect::new(0x1f04, 6, 4),
        victory: [
            SpriteRect::new(0x1f40, 5, 6),
            SpriteRect::new(0x1f46, 5, 6),
        ],
    },
    // 7: GEN (Stage 6 - China, Palette 8, Tiles 0x2000..0x23ff)
    FighterSprites {
        name: "GEN",
        country: "CHINA",
        palette: 8,
        portrait_bg_scroll: 0x4b00,
        portrait_pal_bank: 2,
        idle: [
            SpriteRect::new(0x2000, 4, 6),
            SpriteRect::new(0x2004, 4, 6),
            SpriteRect::new(0x2008, 4, 6),
        ],
        walk: [
            SpriteRect::new(0x2000, 4, 6),
            SpriteRect::new(0x2004, 4, 6),
            SpriteRect::new(0x200c, 4, 6),
            SpriteRect::new(0x20c0, 4, 6),
        ],
        crouch: SpriteRect::new(0x2074, 4, 5),
        jump_up: SpriteRect::new(0x2068, 4, 5),
        jump_tuck: [
            SpriteRect::new(0x22b6, 4, 5),
            SpriteRect::new(0x219c, 4, 5),
        ],
        block_stand: SpriteRect::new(0x206c, 4, 6),
        block_crouch: SpriteRect::new(0x20dc, 4, 5),
        punch_light: SpriteRect::new(0x20c4, 4, 6),
        punch_med: SpriteRect::new(0x2120, 6, 6),
        punch_heavy: SpriteRect::new(0x2127, 5, 6),
        kick_light: SpriteRect::new(0x2180, 6, 6),
        kick_med: SpriteRect::new(0x21f6, 6, 5),
        kick_heavy: SpriteRect::new(0x21e0, 6, 6),
        crouch_punch: SpriteRect::new(0x2251, 5, 5),
        crouch_kick: SpriteRect::new(0x2309, 6, 4),
        jump_punch: SpriteRect::new(0x22b0, 6, 5),
        jump_kick: SpriteRect::new(0x21e0, 6, 6),
        special_windup: SpriteRect::new(0x21e6, 6, 5),
        special_active: [
            SpriteRect::new(0x22b0, 6, 5),
            SpriteRect::new(0x2120, 6, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x2127, 5, 6),
            SpriteRect::new(0x21e0, 6, 6),
        ],
        hit_stand: SpriteRect::new(0x2060, 4, 6),
        hit_air: SpriteRect::new(0x2068, 4, 5),
        ko_down: SpriteRect::new(0x2348, 7, 2),
        victory: [
            SpriteRect::new(0x206c, 4, 6),
            SpriteRect::new(0x21ec, 4, 6),
        ],
    },
    // 8: BIRDIE (Stage 7 - England, Palette 9, Tiles 0x2400..0x28ff)
    FighterSprites {
        name: "BIRDIE",
        country: "ENGLAND",
        palette: 9,
        portrait_bg_scroll: 0x5480,
        portrait_pal_bank: 3,
        idle: [
            SpriteRect::new(0x2400, 4, 8),
            SpriteRect::new(0x2404, 4, 8),
            SpriteRect::new(0x2408, 4, 8),
        ],
        walk: [
            SpriteRect::new(0x2400, 4, 8),
            SpriteRect::new(0x2404, 4, 8),
            SpriteRect::new(0x2408, 4, 8),
            SpriteRect::new(0x2488, 4, 8),
        ],
        crouch: SpriteRect::new(0x240c, 4, 6),
        jump_up: SpriteRect::new(0x258c, 4, 6),
        jump_tuck: [
            SpriteRect::new(0x258c, 4, 6),
            SpriteRect::new(0x268c, 4, 6),
        ],
        block_stand: SpriteRect::new(0x2584, 4, 8),
        block_crouch: SpriteRect::new(0x268c, 4, 6),
        punch_light: SpriteRect::new(0x2482, 6, 8),
        punch_med: SpriteRect::new(0x26a0, 5, 8),
        punch_heavy: SpriteRect::new(0x2501, 7, 8),
        kick_light: SpriteRect::new(0x2726, 4, 8),
        kick_med: SpriteRect::new(0x27a8, 7, 8),
        kick_heavy: SpriteRect::new(0x27a8, 7, 8),
        crouch_punch: SpriteRect::new(0x2720, 6, 6),
        crouch_kick: SpriteRect::new(0x28a0, 6, 6),
        jump_punch: SpriteRect::new(0x26b6, 6, 7),
        jump_kick: SpriteRect::new(0x258c, 4, 6),
        special_windup: SpriteRect::new(0x250c, 4, 8),
        special_active: [
            SpriteRect::new(0x247c, 4, 9),
            SpriteRect::new(0x26b6, 6, 7),
        ],
        shoryuken: [
            SpriteRect::new(0x247c, 4, 9),
            SpriteRect::new(0x2501, 7, 8),
        ],
        hit_stand: SpriteRect::new(0x2600, 4, 8),
        hit_air: SpriteRect::new(0x2618, 5, 7),
        ko_down: SpriteRect::new(0x2680, 9, 2),
        victory: [
            SpriteRect::new(0x28ab, 5, 6),
            SpriteRect::new(0x2825, 5, 8),
        ],
    },
    // 9: EAGLE (Stage 8 - England, Palette 10, Tiles 0x2900..0x2bff)
    FighterSprites {
        name: "EAGLE",
        country: "ENGLAND",
        palette: 10,
        portrait_bg_scroll: 0x5e00,
        portrait_pal_bank: 3,
        idle: [
            SpriteRect::new(0x2920, 4, 6),
            SpriteRect::new(0x2924, 4, 6),
            SpriteRect::new(0x2928, 4, 6),
        ],
        walk: [
            SpriteRect::new(0x2920, 4, 6),
            SpriteRect::new(0x2924, 4, 6),
            SpriteRect::new(0x292c, 4, 6),
            SpriteRect::new(0x298c, 4, 6),
        ],
        crouch: SpriteRect::new(0x2a40, 4, 5),
        jump_up: SpriteRect::new(0x29ec, 4, 6),
        jump_tuck: [
            SpriteRect::new(0x2aac, 4, 6),
            SpriteRect::new(0x2aa8, 3, 6),
        ],
        block_stand: SpriteRect::new(0x292c, 4, 6),
        block_crouch: SpriteRect::new(0x29f8, 4, 5),
        punch_light: SpriteRect::new(0x2981, 7, 6),
        punch_med: SpriteRect::new(0x29e1, 6, 6),
        punch_heavy: SpriteRect::new(0x2b00, 8, 6),
        kick_light: SpriteRect::new(0x2988, 4, 6),
        kick_med: SpriteRect::new(0x2a4a, 6, 6),
        kick_heavy: SpriteRect::new(0x2b08, 8, 6),
        crouch_punch: SpriteRect::new(0x2a44, 6, 5),
        crouch_kick: SpriteRect::new(0x2a44, 6, 5),
        jump_punch: SpriteRect::new(0x29ec, 4, 6),
        jump_kick: SpriteRect::new(0x2aac, 4, 6),
        special_windup: SpriteRect::new(0x2aa0, 4, 6),
        special_active: [
            SpriteRect::new(0x2b00, 8, 6),
            SpriteRect::new(0x2b08, 8, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x29ec, 4, 6),
            SpriteRect::new(0x2a4a, 6, 6),
        ],
        hit_stand: SpriteRect::new(0x2aa4, 4, 6),
        hit_air: SpriteRect::new(0x2aa8, 3, 6),
        ko_down: SpriteRect::new(0x2b69, 7, 2),
        victory: [
            SpriteRect::new(0x2b60, 4, 6),
            SpriteRect::new(0x2b64, 4, 6),
        ],
    },
    // 10: ADON (Stage 9 - Thailand, Palette 11, Tiles 0x3060..0x33ff)
    FighterSprites {
        name: "ADON",
        country: "THAILAND",
        palette: 11,
        portrait_bg_scroll: 0x6780,
        portrait_pal_bank: 4,
        idle: [
            SpriteRect::new(0x3060, 4, 6),
            SpriteRect::new(0x3064, 4, 6),
            SpriteRect::new(0x3068, 4, 6),
        ],
        walk: [
            SpriteRect::new(0x3060, 4, 6),
            SpriteRect::new(0x3068, 4, 6),
            SpriteRect::new(0x306c, 4, 6),
            SpriteRect::new(0x30c0, 4, 6),
        ],
        crouch: SpriteRect::new(0x324c, 4, 6),
        jump_up: SpriteRect::new(0x3244, 4, 6),
        jump_tuck: [
            SpriteRect::new(0x3248, 4, 5),
            SpriteRect::new(0x32a5, 3, 5),
        ],
        block_stand: SpriteRect::new(0x3128, 4, 6),
        block_crouch: SpriteRect::new(0x324c, 4, 6),
        punch_light: SpriteRect::new(0x30c4, 6, 6),
        punch_med: SpriteRect::new(0x30ca, 6, 6),
        punch_heavy: SpriteRect::new(0x3304, 6, 6),
        kick_light: SpriteRect::new(0x312c, 4, 6),
        kick_med: SpriteRect::new(0x3184, 6, 6),
        kick_heavy: SpriteRect::new(0x318a, 6, 6),
        crouch_punch: SpriteRect::new(0x3304, 6, 6),
        crouch_kick: SpriteRect::new(0x31e9, 5, 6),
        jump_punch: SpriteRect::new(0x330a, 6, 4),
        jump_kick: SpriteRect::new(0x330a, 6, 4),
        special_windup: SpriteRect::new(0x3244, 4, 6),
        special_active: [
            SpriteRect::new(0x330a, 6, 4),
            SpriteRect::new(0x318a, 6, 6),
        ],
        shoryuken: [
            SpriteRect::new(0x3244, 4, 6),
            SpriteRect::new(0x3184, 6, 6),
        ],
        hit_stand: SpriteRect::new(0x3180, 4, 6),
        hit_air: SpriteRect::new(0x32a0, 4, 5),
        ko_down: SpriteRect::new(0x32e8, 7, 2),
        victory: [
            SpriteRect::new(0x3366, 4, 6),
            SpriteRect::new(0x336a, 5, 6),
        ],
    },
    // 11: SAGAT (Stage 10 Final Boss - Thailand, Palette 12, Tiles 0x2c00..0x2fff)
    FighterSprites {
        name: "SAGAT",
        country: "THAILAND",
        palette: 12,
        portrait_bg_scroll: 0x7100,
        portrait_pal_bank: 4,
        idle: [
            SpriteRect::new(0x2c00, 4, 8),
            SpriteRect::new(0x2c04, 5, 8),
            SpriteRect::new(0x2c0b, 5, 8),
        ],
        walk: [
            SpriteRect::new(0x2c00, 4, 8),
            SpriteRect::new(0x2c80, 5, 8),
            SpriteRect::new(0x2c8c, 4, 8),
            SpriteRect::new(0x2d06, 4, 8),
        ],
        crouch: SpriteRect::new(0x2d80, 4, 8),
        jump_up: SpriteRect::new(0x2d0b, 5, 8),
        jump_tuck: [
            SpriteRect::new(0x2d8c, 4, 8),
            SpriteRect::new(0x2d0b, 5, 8),
        ],
        block_stand: SpriteRect::new(0x2e80, 4, 8),
        block_crouch: SpriteRect::new(0x2e0c, 4, 8),
        punch_light: SpriteRect::new(0x2c80, 5, 8),
        punch_med: SpriteRect::new(0x2c86, 6, 8),
        punch_heavy: SpriteRect::new(0x2f16, 8, 8),
        kick_light: SpriteRect::new(0x2d06, 4, 8),
        kick_med: SpriteRect::new(0x2d84, 6, 8),
        kick_heavy: SpriteRect::new(0x2d84, 6, 8),
        crouch_punch: SpriteRect::new(0x2c86, 6, 8),
        crouch_kick: SpriteRect::new(0x2d06, 4, 8),
        jump_punch: SpriteRect::new(0x2d0b, 5, 8),
        jump_kick: SpriteRect::new(0x2d8c, 4, 8),
        special_windup: SpriteRect::new(0x2f00, 5, 8),
        special_active: [
            SpriteRect::new(0x2f16, 8, 8),
            SpriteRect::new(0x2f16, 8, 8),
        ],
        shoryuken: [
            SpriteRect::new(0x2d0b, 5, 8),
            SpriteRect::new(0x2d8c, 4, 8),
        ],
        hit_stand: SpriteRect::new(0x2e00, 5, 8),
        hit_air: SpriteRect::new(0x2e06, 4, 8),
        ko_down: SpriteRect::new(0x2e88, 8, 2),
        victory: [
            SpriteRect::new(0x2e84, 4, 8),
            SpriteRect::new(0x2e80, 4, 8),
        ],
    },
];

/// Extracted projectile & hit-spark sprites from `gfx3`.
pub const SPR_HADOUKEN_BALL: SpriteRect = SpriteRect::new(0x01e8, 2, 2);
pub const SPR_HADOUKEN_TRAIL: SpriteRect = SpriteRect::new(0x01e4, 2, 2);
pub const SPR_SHURIKEN_A: SpriteRect = SpriteRect::new(0x0e6d, 1, 1);
pub const SPR_SHURIKEN_B: SpriteRect = SpriteRect::new(0x0e6e, 1, 1);
pub const SPR_TIGER_SHOT_HI: SpriteRect = SpriteRect::new(0x3048, 2, 2);
pub const SPR_TIGER_SHOT_LO: SpriteRect = SpriteRect::new(0x304d, 1, 2);
pub const SPR_HIT_SPARK_SM: SpriteRect = SpriteRect::new(0x0564, 2, 2);
pub const SPR_HIT_SPARK_LG: SpriteRect = SpriteRect::new(0x0566, 2, 2);
pub const SPR_BONUS_TILES_STACK: [SpriteRect; 4] = [
    SpriteRect::new(0x3002, 2, 4),
    SpriteRect::new(0x3006, 2, 4),
    SpriteRect::new(0x300a, 2, 4),
    SpriteRect::new(0x300e, 2, 4),
];
