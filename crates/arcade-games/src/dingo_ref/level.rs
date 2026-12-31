//! Biome definitions, fixed traversable geometry, enemies, food, and bosses for Dingo Dash.

use arcade_core::Color;

use super::assets::*;
use super::physics::{TileKind, Vec2};

pub const LEVEL_FLOOR_Y: f32 = -180.0;
pub const BOSS_TRIGGER_X: f32 = 3420.0;
pub const ARENA_LEFT_X: f32 = 3380.0;
pub const ARENA_RIGHT_X: f32 = 4340.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiomeId {
    CoastalForest,
    Rainforest,
    TropicalBeach,
    SemiAridBush,
    DeepDesert,
    Sydney,
}

impl BiomeId {
    pub const ALL: [BiomeId; 6] = [
        BiomeId::CoastalForest,
        BiomeId::Rainforest,
        BiomeId::TropicalBeach,
        BiomeId::SemiAridBush,
        BiomeId::DeepDesert,
        BiomeId::Sydney,
    ];

    pub const fn index(self) -> usize {
        match self {
            BiomeId::CoastalForest => 0,
            BiomeId::Rainforest => 1,
            BiomeId::TropicalBeach => 2,
            BiomeId::SemiAridBush => 3,
            BiomeId::DeepDesert => 4,
            BiomeId::Sydney => 5,
        }
    }

    pub const fn stage_number(self) -> usize {
        self.index() + 1
    }

    #[allow(dead_code)]
    pub const fn from_index(i: usize) -> Self {
        match i % 6 {
            0 => BiomeId::CoastalForest,
            1 => BiomeId::Rainforest,
            2 => BiomeId::TropicalBeach,
            3 => BiomeId::SemiAridBush,
            4 => BiomeId::DeepDesert,
            _ => BiomeId::Sydney,
        }
    }

    pub const fn next(self) -> Option<Self> {
        match self {
            BiomeId::CoastalForest => Some(BiomeId::Rainforest),
            BiomeId::Rainforest => Some(BiomeId::TropicalBeach),
            BiomeId::TropicalBeach => Some(BiomeId::SemiAridBush),
            BiomeId::SemiAridBush => Some(BiomeId::DeepDesert),
            BiomeId::DeepDesert => Some(BiomeId::Sydney),
            BiomeId::Sydney => None,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            BiomeId::CoastalForest => "COASTAL FOREST",
            BiomeId::Rainforest => "RAINFOREST",
            BiomeId::TropicalBeach => "TROPICAL BEACH",
            BiomeId::SemiAridBush => "SEMI-ARID BUSH",
            BiomeId::DeepDesert => "DEEP DESERT",
            BiomeId::Sydney => "SYDNEY",
        }
    }

    pub const fn short_title(self) -> &'static str {
        match self {
            BiomeId::CoastalForest => "COASTAL",
            BiomeId::Rainforest => "RAINFOR",
            BiomeId::TropicalBeach => "BEACH",
            BiomeId::SemiAridBush => "BUSH",
            BiomeId::DeepDesert => "DESERT",
            BiomeId::Sydney => "SYDNEY",
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            BiomeId::CoastalForest => "Stage 1/6  |  Boss: The Alpha Roo",
            BiomeId::Rainforest => "Stage 2/6  |  Boss: Matriarch Cassowary",
            BiomeId::TropicalBeach => "Stage 3/6  |  Boss: King Saltie",
            BiomeId::SemiAridBush => "Stage 4/6  |  Boss: The Station Boss",
            BiomeId::DeepDesert => "Stage 5/6  |  Boss: The Ghan",
            BiomeId::Sydney => "Stage 6/6  |  Boss: Harbour Mega-Truck",
        }
    }

    pub const fn boss_name(self) -> &'static str {
        match self {
            BiomeId::CoastalForest => "THE ALPHA ROO",
            BiomeId::Rainforest => "MATRIARCH CASSOWARY",
            BiomeId::TropicalBeach => "KING SALTIE",
            BiomeId::SemiAridBush => "THE STATION BOSS",
            BiomeId::DeepDesert => "THE GHAN",
            BiomeId::Sydney => "HARBOUR MEGA-TRUCK",
        }
    }

    pub const fn pano_img(self) -> usize {
        match self {
            BiomeId::CoastalForest => IMG_BG_COASTAL,
            BiomeId::Rainforest => IMG_BG_RAINFOREST,
            BiomeId::TropicalBeach => IMG_BG_BEACH,
            BiomeId::SemiAridBush => IMG_BG_SEMIARID,
            BiomeId::DeepDesert => IMG_BG_DESERT,
            BiomeId::Sydney => IMG_BG_SYDNEY,
        }
    }

    pub const fn ground_img(self) -> usize {
        match self {
            BiomeId::CoastalForest => IMG_GROUND_COASTAL,
            BiomeId::Rainforest => IMG_GROUND_RAINFOREST,
            BiomeId::TropicalBeach => IMG_GROUND_BEACH,
            BiomeId::SemiAridBush => IMG_GROUND_SEMIARID,
            BiomeId::DeepDesert => IMG_GROUND_DESERT,
            BiomeId::Sydney => IMG_GROUND_SYDNEY,
        }
    }

    pub const fn platform_img(self) -> usize {
        match self {
            BiomeId::CoastalForest => IMG_PLAT_COASTAL,
            BiomeId::Rainforest => IMG_PLAT_RAINFOREST,
            BiomeId::TropicalBeach => IMG_PLAT_BEACH,
            BiomeId::SemiAridBush => IMG_PLAT_SEMIARID,
            BiomeId::DeepDesert => IMG_PLAT_DESERT,
            BiomeId::Sydney => IMG_PLAT_SYDNEY,
        }
    }

    pub const fn climb_img(self) -> usize {
        match self {
            BiomeId::CoastalForest | BiomeId::Rainforest => IMG_CLIMB_EUCALYPTUS,
            BiomeId::TropicalBeach => IMG_CLIMB_PALM,
            BiomeId::SemiAridBush | BiomeId::DeepDesert => IMG_CLIMB_ROCK,
            BiomeId::Sydney => IMG_CLIMB_SANDSTONE,
        }
    }

    pub const fn music_snd(self) -> usize {
        match self {
            BiomeId::CoastalForest => SND_MUSIC_COASTAL,
            BiomeId::Rainforest => SND_MUSIC_RAINFOREST,
            BiomeId::TropicalBeach => SND_MUSIC_BEACH,
            BiomeId::SemiAridBush => SND_MUSIC_SEMIARID,
            BiomeId::DeepDesert => SND_MUSIC_DESERT,
            BiomeId::Sydney => SND_MUSIC_SYDNEY,
        }
    }

    pub const fn heat_haze(self) -> f32 {
        match self {
            BiomeId::CoastalForest | BiomeId::Rainforest => 0.0,
            BiomeId::TropicalBeach => 0.14,
            BiomeId::SemiAridBush => 0.28,
            BiomeId::DeepDesert => 0.92,
            BiomeId::Sydney => 0.06,
        }
    }

    pub const fn has_highway(self) -> bool {
        matches!(self, BiomeId::SemiAridBush | BiomeId::DeepDesert | BiomeId::Sydney)
    }

    pub const fn has_rail(self) -> bool {
        matches!(self, BiomeId::DeepDesert)
    }

    pub const fn ambient_color(self) -> (u8, u8, u8) {
        match self {
            BiomeId::CoastalForest => (224, 245, 235),
            BiomeId::Rainforest => (115, 224, 108),
            BiomeId::TropicalBeach => (235, 250, 255),
            BiomeId::SemiAridBush => (242, 174, 96),
            BiomeId::DeepDesert => (255, 198, 112),
            BiomeId::Sydney => (255, 224, 172),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SolidBlock {
    pub pos: Vec2,
    pub size: Vec2,
    pub img_id: usize,
    pub kind: TileKind,
    pub tile_x: bool,
    pub tile_y: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Fence {
    pub pos: Vec2,
    pub half: Vec2,
    pub broken: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct HollowLog {
    pub pos: Vec2,
    pub half: Vec2,
    pub intact: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoodKind {
    Goanna,
    Rabbit,
    Roadkill,
}

impl FoodKind {
    pub fn rewards(self) -> (f32, i32, u64, Color) {
        match self {
            FoodKind::Goanna => (20.0, 0, 100, Color::rgb(118, 184, 72)),
            FoodKind::Rabbit => (50.0, 1, 500, Color::rgb(214, 188, 158)),
            FoodKind::Roadkill => (40.0, 1, 250, Color::rgb(194, 66, 56)),
        }
    }

    pub fn img_id(self) -> usize {
        match self {
            FoodKind::Goanna => IMG_FOOD_GOANNA,
            FoodKind::Rabbit => IMG_FOOD_RABBIT,
            FoodKind::Roadkill => IMG_FOOD_ROADKILL,
        }
    }

    pub fn display_size(self) -> Vec2 {
        match self {
            FoodKind::Goanna => Vec2::new(66.0, 30.0),
            FoodKind::Rabbit => Vec2::new(54.0, 34.0),
            FoodKind::Roadkill => Vec2::new(54.0, 38.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FoodItem {
    pub kind: FoodKind,
    pub pos: Vec2,
    pub base_x: f32,
    pub base_y: f32,
    pub half: Vec2,
    pub hop_timer: f32,
    pub dir: f32,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Kangaroo,
    Emu,
    Cassowary,
    TreeSnake,
    Farmer,
    Kelpie,
    Eagle,
    Shark,
    Crocodile,
    Bulldog,
    CityCar,
    DeliveryTruck,
    Ute,
    RoadTrain,
    FreightTrain,
}

#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub hp: i32,
    pub pos: Vec2,
    pub origin: Vec2,
    pub half: Vec2,
    pub display_size: Vec2,
    pub dir: f32,
    pub timer: f32,
    pub state: u8,
    pub speed: f32,
    pub horn_played: bool,
    pub alive: bool,
    pub hit_flash: f32,
    pub hurt_invuln: f32,
    pub vel_x: f32,
    pub turn_lock: f32,
    pub hop_phase: f32,
    pub anim_phase: f32,
    pub squash: Vec2,
    pub min_x: f32,
    pub max_x: f32,
    pub vx: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Boss {
    pub biome: BiomeId,
    pub hp: i32,
    pub max_hp: i32,
    pub pos: Vec2,
    pub half: Vec2,
    pub display_size: Vec2,
    pub dir: f32,
    pub phase_timer: f32,
    pub vulnerable: bool,
    pub hit_flash: f32,
    pub hurt_invuln: f32,
    pub attack_idx: u8,
    pub vel_x: f32,
    pub anim_phase: f32,
    pub squash: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct Projectile {
    pub pos: Vec2,
    pub vel: Vec2,
    pub half: Vec2,
    pub life: f32,
    pub damage: i32,
    pub soft_glow: bool,
    pub from_player: bool,
    pub color: (u8, u8, u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub gravity: f32,
    pub size: f32,
    pub color: (u8, u8, u8),
}

pub struct BiomeData {
    pub solids: Vec<SolidBlock>,
    pub fences: Vec<Fence>,
    pub logs: Vec<HollowLog>,
    pub food: Vec<FoodItem>,
    pub enemies: Vec<Enemy>,
}

fn block(x: f32, y: f32, w: f32, h: f32, img_id: usize, kind: TileKind, tile_x: bool, tile_y: bool) -> SolidBlock {
    SolidBlock { pos: Vec2::new(x, y), size: Vec2::new(w, h), img_id, kind, tile_x, tile_y }
}

fn fence(x: f32, y_bottom: f32) -> Fence {
    Fence { pos: Vec2::new(x, y_bottom + 36.0), half: Vec2::new(16.0, 34.0), broken: false }
}

fn hollow_log(x: f32, y_bottom: f32) -> HollowLog {
    HollowLog { pos: Vec2::new(x, y_bottom + 30.0), half: Vec2::new(46.0, 28.0), intact: true }
}

fn food(x: f32, y: f32, kind: FoodKind) -> FoodItem {
    let sz = kind.display_size();
    FoodItem {
        kind,
        pos: Vec2::new(x, y),
        base_x: x,
        base_y: y,
        half: Vec2::new(sz.x * 0.45, sz.y * 0.45),
        hop_timer: 0.0,
        dir: 1.0,
        alive: true,
    }
}

fn enemy(x: f32, y: f32, kind: EnemyKind) -> Enemy {
    let (hp, half, display_size, dir, timer, speed, min_x, max_x) = match kind {
        EnemyKind::Kangaroo => (2, Vec2::new(28.0, 38.0), Vec2::new(92.0, 102.0), -1.0, 0.0, 155.0, 0.0, 0.0),
        EnemyKind::Emu => (1, Vec2::new(28.0, 36.0), Vec2::new(94.0, 98.0), -1.0, 0.0, 270.0, 0.0, 0.0),
        EnemyKind::Cassowary => (3, Vec2::new(30.0, 42.0), Vec2::new(96.0, 108.0), -1.0, 0.0, 340.0, 0.0, 0.0),
        EnemyKind::TreeSnake => (1, Vec2::new(22.0, 26.0), Vec2::new(68.0, 60.0), 1.0, 0.0, 290.0, 0.0, 0.0),
        EnemyKind::Farmer => (2, Vec2::new(22.0, 42.0), Vec2::new(86.0, 108.0), -1.0, 1.2, 65.0, 0.0, 0.0),
        EnemyKind::Kelpie => (1, Vec2::new(24.0, 18.0), Vec2::new(82.0, 50.0), -1.0, 0.0, 245.0, 0.0, 0.0),
        EnemyKind::Eagle => (1, Vec2::new(34.0, 22.0), Vec2::new(104.0, 82.0), -1.0, 0.0, 280.0, 0.0, 0.0),
        EnemyKind::Shark => (2, Vec2::new(42.0, 20.0), Vec2::new(118.0, 50.0), -1.0, 0.0, 175.0, 0.0, 0.0),
        EnemyKind::Crocodile => (2, Vec2::new(56.0, 20.0), Vec2::new(146.0, 38.0), -1.0, 0.0, 275.0, 0.0, 0.0),
        EnemyKind::Bulldog => (2, Vec2::new(28.0, 26.0), Vec2::new(88.0, 54.0), -1.0, 0.0, 265.0, 0.0, 0.0),
        EnemyKind::CityCar => (99, Vec2::new(66.0, 28.0), Vec2::new(164.0, 56.0), -1.0, 0.0, 430.0, 0.0, 0.0),
        EnemyKind::DeliveryTruck => (99, Vec2::new(90.0, 46.0), Vec2::new(204.0, 104.0), -1.0, 0.0, 215.0, x - 360.0, x + 360.0),
        EnemyKind::Ute => (99, Vec2::new(76.0, 32.0), Vec2::new(178.0, 72.0), -1.0, 0.0, 460.0, 0.0, 0.0),
        EnemyKind::RoadTrain => (99, Vec2::new(127.0, 44.0), Vec2::new(288.0, 96.0), -1.0, 0.0, 260.0, x - 420.0, x + 420.0),
        EnemyKind::FreightTrain => (999, Vec2::new(158.0, 48.0), Vec2::new(340.0, 102.0), -1.0, 0.0, 560.0, 0.0, 0.0),
    };
    let vx = match kind {
        EnemyKind::RoadTrain => -260.0,
        EnemyKind::DeliveryTruck => -215.0,
        _ => 0.0,
    };
    Enemy {
        kind,
        hp,
        pos: Vec2::new(x, y),
        origin: Vec2::new(x, y),
        half,
        display_size,
        dir,
        timer,
        state: 0,
        speed,
        horn_played: false,
        alive: true,
        hit_flash: 0.0,
        hurt_invuln: 0.0,
        vel_x: 0.0,
        turn_lock: 0.0,
        hop_phase: 0.0,
        anim_phase: 0.0,
        squash: Vec2::new(1.0, 1.0),
        min_x,
        max_x,
        vx,
    }
}

pub fn build_biome(biome: BiomeId) -> BiomeData {
    let floor_top = LEVEL_FLOOR_Y;
    let floor_h = 180.0;
    let floor_cy = floor_top - floor_h * 0.5;
    let floor_kind = if biome.has_highway() { TileKind::Road } else { TileKind::Ground };
    let floor_img = if biome == BiomeId::Sydney {
        IMG_GROUND_SYDNEY
    } else if biome.has_highway() {
        IMG_ROAD_ASPHALT
    } else {
        biome.ground_img()
    };
    let climb_img = biome.climb_img();
    let plat_img = biome.platform_img();

    let mut solids = vec![
        block(2100.0, floor_cy, 5000.0, floor_h, floor_img, floor_kind, true, false),
        block(-180.0, 160.0, 56.0, 800.0, climb_img, TileKind::Wall, false, true),
        block(ARENA_RIGHT_X + 24.0, 160.0, 56.0, 800.0, climb_img, TileKind::Wall, false, true),
    ];
    let mut fences = Vec::new();
    let mut logs = Vec::new();
    let mut food_items = Vec::new();
    let mut enemies = Vec::new();

    match biome {
        BiomeId::CoastalForest => {
            for (x, y, w) in [
                (420.0, -70.0, 190.0),
                (720.0, 20.0, 200.0),
                (878.0, -88.0, 140.0),
                (1120.0, -88.0, 220.0),
                (1520.0, 35.0, 190.0),
                (1678.0, -88.0, 140.0),
                (1910.0, -88.0, 200.0),
                (2380.0, 45.0, 190.0),
                (2820.0, -40.0, 220.0),
                (3120.0, 30.0, 190.0),
                (3640.0, -40.0, 170.0),
                (4080.0, -40.0, 170.0),
            ] {
                solids.push(block(x, y, w, 28.0, plat_img, TileKind::OneWayPlatform, true, false));
            }
            solids.push(block(980.0, floor_top + 82.0, 48.0, 164.0, climb_img, TileKind::ClimbWall, false, true));
            solids.push(block(1780.0, floor_top + 82.0, 48.0, 164.0, climb_img, TileKind::ClimbWall, false, true));
            fences.extend([fence(1340.0, floor_top), fence(2600.0, floor_top)]);
            food_items.extend([
                food(420.0, -38.0, FoodKind::Goanna),
                food(720.0, 52.0, FoodKind::Rabbit),
                food(1240.0, floor_top + 22.0, FoodKind::Goanna),
                food(1520.0, 68.0, FoodKind::Rabbit),
                food(1910.0, -56.0, FoodKind::Goanna),
                food(2380.0, 78.0, FoodKind::Rabbit),
                food(2860.0, -8.0, FoodKind::Roadkill),
                food(3640.0, -8.0, FoodKind::Goanna),
            ]);
            enemies.extend([
                enemy(620.0, floor_top + 48.0, EnemyKind::Kangaroo),
                enemy(1080.0, floor_top + 44.0, EnemyKind::Emu),
                enemy(1580.0, floor_top + 48.0, EnemyKind::Kangaroo),
                enemy(2120.0, floor_top + 44.0, EnemyKind::Emu),
                enemy(2480.0, floor_top + 48.0, EnemyKind::Kangaroo),
                enemy(2940.0, floor_top + 48.0, EnemyKind::Kangaroo),
            ]);
        }
        BiomeId::Rainforest => {
            for (x, y, w) in [
                (380.0, -65.0, 180.0),
                (680.0, 40.0, 200.0),
                (1115.0, -88.0, 190.0),
                (1355.0, -88.0, 150.0),
                (1420.0, 20.0, 220.0),
                (1860.0, -35.0, 210.0),
                (2240.0, 60.0, 200.0),
                (2372.0, -88.0, 150.0),
                (2615.0, -88.0, 190.0),
                (3060.0, 40.0, 200.0),
                (3660.0, -30.0, 180.0),
                (4060.0, -30.0, 180.0),
            ] {
                solids.push(block(x, y, w, 28.0, plat_img, TileKind::OneWayPlatform, true, false));
            }
            solids.push(block(1240.0, floor_top + 82.0, 48.0, 164.0, climb_img, TileKind::ClimbWall, false, true));
            solids.push(block(2480.0, floor_top + 82.0, 48.0, 164.0, climb_img, TileKind::ClimbWall, false, true));
            fences.push(fence(1660.0, floor_top));
            logs.extend([hollow_log(3660.0, floor_top), hollow_log(3920.0, floor_top)]);
            food_items.extend([
                food(380.0, -32.0, FoodKind::Goanna),
                food(680.0, 72.0, FoodKind::Rabbit),
                food(1420.0, 52.0, FoodKind::Rabbit),
                food(1900.0, -2.0, FoodKind::Goanna),
                food(2240.0, 92.0, FoodKind::Rabbit),
                food(2615.0, -56.0, FoodKind::Goanna),
                food(3860.0, floor_top + 22.0, FoodKind::Goanna),
            ]);
            enemies.extend([
                enemy(560.0, floor_top + 48.0, EnemyKind::Cassowary),
                enemy(840.0, 190.0, EnemyKind::TreeSnake),
                enemy(1380.0, floor_top + 48.0, EnemyKind::Cassowary),
                enemy(1780.0, 190.0, EnemyKind::TreeSnake),
                enemy(2200.0, floor_top + 48.0, EnemyKind::Cassowary),
                enemy(2600.0, 190.0, EnemyKind::TreeSnake),
                enemy(2940.0, floor_top + 48.0, EnemyKind::Cassowary),
            ]);
        }
        BiomeId::SemiAridBush => {
            for (x, y, w) in [
                (440.0, -60.0, 190.0),
                (820.0, 20.0, 200.0),
                (1280.0, -45.0, 200.0),
                (1720.0, 25.0, 210.0),
                (2180.0, -50.0, 200.0),
                (2640.0, 15.0, 210.0),
                (3080.0, -40.0, 200.0),
                (3660.0, -35.0, 170.0),
                (4060.0, -35.0, 170.0),
            ] {
                solids.push(block(x, y, w, 28.0, plat_img, TileKind::OneWayPlatform, true, false));
            }
            solids.push(block(1040.0, floor_top + 30.0, 58.0, 60.0, climb_img, TileKind::Wall, false, true));
            solids.push(block(1960.0, floor_top + 30.0, 58.0, 60.0, climb_img, TileKind::Wall, false, true));
            fences.extend([fence(1520.0, floor_top), fence(2440.0, floor_top)]);
            food_items.extend([
                food(560.0, floor_top + 22.0, FoodKind::Roadkill),
                food(820.0, 52.0, FoodKind::Rabbit),
                food(1460.0, floor_top + 22.0, FoodKind::Roadkill),
                food(1740.0, 58.0, FoodKind::Goanna),
                food(2240.0, floor_top + 22.0, FoodKind::Roadkill),
                food(2660.0, 48.0, FoodKind::Rabbit),
                food(3660.0, -2.0, FoodKind::Roadkill),
            ]);
            enemies.extend([
                enemy(760.0, floor_top + 48.0, EnemyKind::Farmer),
                enemy(930.0, floor_top + 28.0, EnemyKind::Kelpie),
                enemy(1500.0, floor_top + 40.0, EnemyKind::Ute),
                enemy(1860.0, floor_top + 48.0, EnemyKind::Farmer),
                enemy(2120.0, floor_top + 28.0, EnemyKind::Kelpie),
                enemy(2580.0, floor_top + 40.0, EnemyKind::Ute),
                enemy(2940.0, floor_top + 48.0, EnemyKind::Farmer),
            ]);
        }
        BiomeId::TropicalBeach => {
            for (x, y, w) in [
                (400.0, -68.0, 190.0),
                (720.0, 24.0, 200.0),
                (1080.0, -88.0, 170.0),
                (1320.0, -88.0, 160.0),
                (1600.0, 28.0, 200.0),
                (1980.0, -88.0, 180.0),
                (2220.0, -88.0, 160.0),
                (2580.0, 22.0, 200.0),
                (2980.0, -58.0, 200.0),
                (3640.0, -40.0, 180.0),
                (4060.0, -40.0, 180.0),
            ] {
                solids.push(block(x, y, w, 28.0, plat_img, TileKind::OneWayPlatform, true, false));
            }
            solids.push(block(1200.0, floor_top + 82.0, 48.0, 164.0, climb_img, TileKind::ClimbWall, false, true));
            solids.push(block(2100.0, floor_top + 82.0, 48.0, 164.0, climb_img, TileKind::ClimbWall, false, true));
            fences.push(fence(1640.0, floor_top));
            food_items.extend([
                food(400.0, -36.0, FoodKind::Goanna),
                food(720.0, 56.0, FoodKind::Rabbit),
                food(1600.0, 60.0, FoodKind::Rabbit),
                food(2000.0, -56.0, FoodKind::Goanna),
                food(2580.0, 54.0, FoodKind::Rabbit),
                food(3640.0, -8.0, FoodKind::Goanna),
            ]);
            enemies.extend([
                enemy(620.0, floor_top + 30.0, EnemyKind::Crocodile),
                enemy(920.0, floor_top + 60.0, EnemyKind::Shark),
                enemy(1460.0, floor_top + 30.0, EnemyKind::Crocodile),
                enemy(1860.0, floor_top + 60.0, EnemyKind::Shark),
                enemy(2400.0, floor_top + 30.0, EnemyKind::Crocodile),
                enemy(2860.0, floor_top + 60.0, EnemyKind::Shark),
            ]);
        }
        BiomeId::DeepDesert => {
            for (x, y, w) in [
                (400.0, -55.0, 180.0),
                (760.0, 35.0, 190.0),
                (1180.0, -76.0, 200.0),
                (1600.0, 45.0, 200.0),
                (2060.0, -76.0, 200.0),
                (2480.0, 50.0, 200.0),
                (2920.0, -30.0, 210.0),
                (3220.0, 40.0, 170.0),
                (3620.0, -25.0, 190.0),
                (4040.0, -25.0, 190.0),
            ] {
                solids.push(block(x, y, w, 28.0, plat_img, TileKind::OneWayPlatform, true, false));
            }
            solids.push(block(1400.0, floor_top + 185.0, 54.0, 140.0, climb_img, TileKind::ClimbWall, false, true));
            solids.push(block(2280.0, floor_top + 185.0, 54.0, 140.0, climb_img, TileKind::ClimbWall, false, true));
            fences.push(fence(960.0, floor_top));
            food_items.extend([
                food(480.0, floor_top + 22.0, FoodKind::Roadkill),
                food(760.0, 68.0, FoodKind::Goanna),
                food(1240.0, floor_top + 22.0, FoodKind::Roadkill),
                food(1600.0, 78.0, FoodKind::Rabbit),
                food(2120.0, floor_top + 22.0, FoodKind::Roadkill),
                food(2480.0, 82.0, FoodKind::Rabbit),
                food(3620.0, 8.0, FoodKind::Roadkill),
            ]);
            enemies.extend([
                enemy(900.0, 175.0, EnemyKind::Eagle),
                enemy(1360.0, floor_top + 48.0, EnemyKind::RoadTrain),
                enemy(1900.0, 185.0, EnemyKind::Eagle),
                enemy(2360.0, floor_top + 52.0, EnemyKind::FreightTrain),
                enemy(2740.0, 175.0, EnemyKind::Eagle),
                enemy(3100.0, floor_top + 48.0, EnemyKind::RoadTrain),
            ]);
        }
        BiomeId::Sydney => {
            for (x, y, w) in [
                (420.0, -64.0, 190.0),
                (780.0, 32.0, 200.0),
                (1180.0, -76.0, 200.0),
                (1580.0, 38.0, 210.0),
                (2020.0, -76.0, 200.0),
                (2440.0, 40.0, 210.0),
                (2880.0, -48.0, 210.0),
                (3640.0, -32.0, 180.0),
                (4060.0, -32.0, 180.0),
            ] {
                solids.push(block(x, y, w, 28.0, plat_img, TileKind::OneWayPlatform, true, false));
            }
            solids.push(block(1380.0, floor_top + 195.0, 54.0, 130.0, climb_img, TileKind::ClimbWall, false, true));
            solids.push(block(2240.0, floor_top + 195.0, 54.0, 130.0, climb_img, TileKind::ClimbWall, false, true));
            fences.push(fence(980.0, floor_top));
            food_items.extend([
                food(420.0, -32.0, FoodKind::Roadkill),
                food(780.0, 64.0, FoodKind::Rabbit),
                food(1240.0, floor_top + 22.0, FoodKind::Roadkill),
                food(1580.0, 70.0, FoodKind::Goanna),
                food(2080.0, floor_top + 22.0, FoodKind::Roadkill),
                food(2440.0, 72.0, FoodKind::Rabbit),
                food(3640.0, 0.0, FoodKind::Roadkill),
            ]);
            enemies.extend([
                enemy(620.0, floor_top + 38.0, EnemyKind::Bulldog),
                enemy(1120.0, floor_top + 36.0, EnemyKind::CityCar),
                enemy(1660.0, floor_top + 52.0, EnemyKind::DeliveryTruck),
                enemy(2080.0, floor_top + 38.0, EnemyKind::Bulldog),
                enemy(2560.0, floor_top + 36.0, EnemyKind::CityCar),
                enemy(2980.0, floor_top + 52.0, EnemyKind::DeliveryTruck),
            ]);
        }
    }

    BiomeData { solids, fences, logs, food: food_items, enemies }
}

pub fn spawn_boss(biome: BiomeId) -> Boss {
    let arena_right = ARENA_RIGHT_X - 190.0;
    match biome {
        BiomeId::CoastalForest => Boss {
            biome,
            hp: 10,
            max_hp: 10,
            pos: Vec2::new(arena_right, LEVEL_FLOOR_Y + 78.0),
            half: Vec2::new(56.0, 74.0),
            display_size: Vec2::new(156.0, 162.0),
            dir: -1.0,
            phase_timer: 1.6,
            vulnerable: true,
            hit_flash: 0.0,
            hurt_invuln: 0.0,
            attack_idx: 0,
            vel_x: 0.0,
            anim_phase: 0.0,
            squash: Vec2::new(1.0, 1.0),
        },
        BiomeId::Rainforest => Boss {
            biome,
            hp: 10,
            max_hp: 10,
            pos: Vec2::new(arena_right, LEVEL_FLOOR_Y + 82.0),
            half: Vec2::new(56.0, 76.0),
            display_size: Vec2::new(150.0, 172.0),
            dir: -1.0,
            phase_timer: 1.4,
            vulnerable: false,
            hit_flash: 0.0,
            hurt_invuln: 0.0,
            attack_idx: 0,
            vel_x: 0.0,
            anim_phase: 0.0,
            squash: Vec2::new(1.0, 1.0),
        },
        BiomeId::TropicalBeach => Boss {
            biome,
            hp: 12,
            max_hp: 12,
            pos: Vec2::new(arena_right, LEVEL_FLOOR_Y + 34.0),
            half: Vec2::new(118.0, 38.0),
            display_size: Vec2::new(292.0, 68.0),
            dir: -1.0,
            phase_timer: 1.6,
            vulnerable: false,
            hit_flash: 0.0,
            hurt_invuln: 0.0,
            attack_idx: 0,
            vel_x: 0.0,
            anim_phase: 0.0,
            squash: Vec2::new(1.0, 1.0),
        },
        BiomeId::SemiAridBush => Boss {
            biome,
            hp: 12,
            max_hp: 12,
            pos: Vec2::new(arena_right, LEVEL_FLOOR_Y + 48.0),
            half: Vec2::new(102.0, 48.0),
            display_size: Vec2::new(228.0, 102.0),
            dir: -1.0,
            phase_timer: 1.8,
            vulnerable: false,
            hit_flash: 0.0,
            hurt_invuln: 0.0,
            attack_idx: 0,
            vel_x: 0.0,
            anim_phase: 0.0,
            squash: Vec2::new(1.0, 1.0),
        },
        BiomeId::DeepDesert => Boss {
            biome,
            hp: 14,
            max_hp: 14,
            pos: Vec2::new(arena_right, LEVEL_FLOOR_Y + 56.0),
            half: Vec2::new(124.0, 56.0),
            display_size: Vec2::new(274.0, 118.0),
            dir: -1.0,
            phase_timer: 1.6,
            vulnerable: true,
            hit_flash: 0.0,
            hurt_invuln: 0.0,
            attack_idx: 0,
            vel_x: 0.0,
            anim_phase: 0.0,
            squash: Vec2::new(1.0, 1.0),
        },
        BiomeId::Sydney => Boss {
            biome,
            hp: 16,
            max_hp: 16,
            pos: Vec2::new(arena_right, LEVEL_FLOOR_Y + 51.0),
            half: Vec2::new(138.0, 54.0),
            display_size: Vec2::new(320.0, 102.0),
            dir: -1.0,
            phase_timer: 1.9,
            vulnerable: false,
            hit_flash: 0.0,
            hurt_invuln: 0.0,
            attack_idx: 0,
            vel_x: 0.0,
            anim_phase: 0.0,
            squash: Vec2::new(1.0, 1.0),
        },
    }
}
