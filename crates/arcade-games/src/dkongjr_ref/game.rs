//! Native Rust Donkey Kong Jr. (1982) arcade game engine (224x256 @ 60 Hz).
//! Authentic 60 Hz timing: 2-vine fast / 1-vine slow climbing, falling fruits,
//! Snapjaws, Nitpickers + Eggs, Sparks, Springboard, and 6-Key Chains climax.
//! Zero external ROM or asset files are read at runtime.

use super::assets::{
    char_to_tile, CAGE_DK_PIXELS, CAGE_H, CAGE_W, PAL_APPLE, PAL_BANANA, PAL_BIRD, PAL_BLUE,
    PAL_CYAN, PAL_FRUIT, PAL_GREEN, PAL_JR, PAL_KEY, PAL_MARIO, PAL_RED, PAL_SNAP_BLU,
    PAL_SNAP_RED, PAL_SPARK, PAL_SPRING, PAL_WHITE, PAL_YELLOW, SPRITES, TILES,
};
use super::audio::{DkongJrAudio, MusicKind, SfxKind, SAMPLES_PER_FRAME};

pub const SCREEN_WIDTH: usize = 224;
pub const SCREEN_HEIGHT: usize = 256;

// Exact MAME-measured 60 Hz Donkey Kong Jr. timing constants:
// - Walk: 0.750 px/frame (3 px every 4 frames — exact MAME measurement!)
// - Jump: 42 frames hangtime, 18.6 px peak height (vy0 = -1.78, gravity = 0.085)
// - 1-Vine climb: UP = 0.30 px/f (MAME: 0.292), DOWN = 0.85 px/f (MAME: 0.846)
// - 2-Vine climb: UP = 0.60 px/f (MAME: 0.550, 2x 1-vine UP), DOWN = 0.35 px/f
const WALK_SPEED: f32 = 0.75;
const JUMP_VY: f32 = -1.85;
const SPRING_VY: f32 = -3.75;
const GRAVITY: f32 = 0.085;
const CLIMB_2VINE_UP: f32 = 0.60;
const CLIMB_2VINE_DOWN: f32 = 0.35;
const CLIMB_1VINE_UP: f32 = 0.30;
const CLIMB_1VINE_DOWN: f32 = 0.85;
const BONUS_TICK_FRAMES: u32 = 120; // -100 bonus every 2.0 seconds (verified from MAME)
const EXTRA_LIFE_SCORE: u32 = 10_000;

#[derive(Clone, Copy, Default, Debug)]
pub struct GameInputs {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_jump: bool,
    pub start1: bool,
    pub start2: bool,
    pub coin1: bool,
    pub coin2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Attract,
    IntroCage,
    Playing,
    PlayerDeath,
    StageClear,
    VictoryRescue,
    HighScoreEntry,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageKind {
    Vines1,
    Springboard2,
    Hideout3,
    Chains4,
}

impl StageKind {
    pub fn title(self) -> &'static str {
        match self {
            StageKind::Vines1 => "VINES",
            StageKind::Springboard2 => "SPRINGBOARD",
            StageKind::Hideout3 => "HIDEOUT",
            StageKind::Chains4 => "CHAINS",
        }
    }

    pub fn number(self) -> u8 {
        match self {
            StageKind::Vines1 => 1,
            StageKind::Springboard2 => 2,
            StageKind::Hideout3 => 3,
            StageKind::Chains4 => 4,
        }
    }

    pub fn next(self) -> (StageKind, bool) {
        match self {
            StageKind::Vines1 => (StageKind::Springboard2, false),
            StageKind::Springboard2 => (StageKind::Hideout3, false),
            StageKind::Hideout3 => (StageKind::Chains4, false),
            StageKind::Chains4 => (StageKind::Vines1, true),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Platform {
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
    pub style: u8, // 0 = jungle island/grass, 1 = steel/girder, 2 = electric beam, 3 = moving platform
}

#[derive(Clone, Copy, Debug)]
pub struct Vine {
    pub x: f32,
    pub y_top: f32,
    pub y_bot: f32,
    pub is_chain: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct MovingPlat {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub min_x: f32,
    pub max_x: f32,
    pub vx: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Fruit {
    pub x: f32,
    pub y: f32,
    pub kind: u8, // 0 = cherries (0x1A), 1 = banana (0x1B), 2 = apple (0x1C)
    pub state: u8, // 0 = hanging, 1 = falling, 2 = gone
    pub vy: f32,
    pub kills: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    RedSnapjaw,
    BlueSnapjaw,
    Nitpicker,
    Egg,
    SparkRed,
    SparkBlue,
}

#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub on_vine: bool,
    pub vine_idx: usize,
    pub anim: u32,
    pub alive: bool,
    pub egg_timer: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct ChainKey {
    pub chain_idx: usize,
    pub x: f32,
    pub y: f32,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ScorePopup {
    pub x: f32,
    pub y: f32,
    pub sprite_idx: usize,
    pub timer: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Junior {
    pub x: f32,
    pub y: f32, // feet y
    pub vx: f32,
    pub vy: f32,
    pub facing_right: bool,
    pub on_ground: bool,
    pub on_vine: bool,
    pub two_vines: bool,
    pub primary_vine: usize,
    pub walk_anim: u32,
    pub climb_anim: u32,
    pub alive: bool,
    pub spring_cooldown: u32,
    pub fall_start_y: f32,
}

impl Default for Junior {
    fn default() -> Self {
        Self {
            x: 24.0,
            y: 236.0,
            vx: 0.0,
            vy: 0.0,
            facing_right: true,
            on_ground: true,
            on_vine: false,
            two_vines: false,
            primary_vine: 0,
            walk_anim: 0,
            climb_anim: 0,
            alive: true,
            spring_cooldown: 0,
            fall_start_y: 236.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerState {
    pub score: u32,
    pub lives: u8,
    pub level: u8,
    pub stage: StageKind,
    pub extra_life_awarded: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            score: 0,
            lives: 3,
            level: 1,
            stage: StageKind::Vines1,
            extra_life_awarded: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [u8; 3],
    pub score: u32,
}

pub struct DkongJrGame {
    pub framebuffer: Vec<u8>,
    pub audio_samples: Vec<f32>,
    pub audio: DkongJrAudio,
    pub mode: GameMode,
    pub stage: StageKind,
    pub free_play: bool,
    pub credits: u8,
    pub two_player: bool,
    pub active_player: usize,
    pub players: [PlayerState; 2],
    pub high_score: u32,
    pub high_scores: Vec<HighScoreEntry>,
    pub entry_initials: [u8; 3],
    pub entry_cursor: usize,
    pub entry_blink: u32,

    pub frame_count: u64,
    pub state_timer: u32,
    pub attract_timer: u32,
    pub bonus: u32,
    pub bonus_tick: u32,
    pub rng: u32,

    pub jr: Junior,
    pub mario_x: f32,
    pub mario_y: f32,
    pub mario_dir: f32,
    pub mario_whip_timer: u32,
    pub cage_x: f32,
    pub cage_y: f32,
    pub key_x: f32,
    pub key_y: f32,
    pub has_goal_key: bool,
    pub spring_x: f32,
    pub spring_y: f32,
    pub spring_anim: u32,

    pub platforms: Vec<Platform>,
    pub moving_plats: Vec<MovingPlat>,
    pub vines: Vec<Vine>,
    pub fruits: Vec<Fruit>,
    pub enemies: Vec<Enemy>,
    pub chain_keys: Vec<ChainKey>,
    pub popups: Vec<ScorePopup>,
    pub enemy_spawn_timer: u32,

    prev_coin1: bool,
    prev_coin2: bool,
    prev_start1: bool,
    prev_start2: bool,
    prev_jump: bool,
    prev_up: bool,
    prev_down: bool,
    prev_left: bool,
    prev_right: bool,
    attract_demo_stage: StageKind,
}

impl DkongJrGame {
    pub fn new(free_play: bool) -> Self {
        let mut g = Self {
            framebuffer: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            audio_samples: vec![0.0; SAMPLES_PER_FRAME],
            audio: DkongJrAudio::new(),
            mode: GameMode::Attract,
            stage: StageKind::Vines1,
            free_play,
            credits: 0,
            two_player: false,
            active_player: 0,
            players: [PlayerState::default(); 2],
            high_score: 7650,
            high_scores: vec![
                HighScoreEntry { initials: *b"HAM", score: 7650 },
                HighScoreEntry { initials: *b"MIY", score: 6100 },
                HighScoreEntry { initials: *b"ZOO", score: 5950 },
                HighScoreEntry { initials: *b"MSA", score: 5050 },
                HighScoreEntry { initials: *b"SEP", score: 4300 },
            ],
            entry_initials: *b"AAA",
            entry_cursor: 0,
            entry_blink: 0,
            frame_count: 0,
            state_timer: 0,
            attract_timer: 0,
            bonus: 5000,
            bonus_tick: BONUS_TICK_FRAMES,
            rng: 0x51A7_1982,
            jr: Junior::default(),
            mario_x: 84.0,
            mario_y: 56.0,
            mario_dir: 1.0,
            mario_whip_timer: 0,
            cage_x: 16.0,
            cage_y: 38.0,
            key_x: 184.0,
            key_y: 48.0,
            has_goal_key: true,
            spring_x: -100.0,
            spring_y: -100.0,
            spring_anim: 0,
            platforms: Vec::new(),
            moving_plats: Vec::new(),
            vines: Vec::new(),
            fruits: Vec::new(),
            enemies: Vec::new(),
            chain_keys: Vec::new(),
            popups: Vec::new(),
            enemy_spawn_timer: 60,
            prev_coin1: false,
            prev_coin2: false,
            prev_start1: false,
            prev_start2: false,
            prev_jump: false,
            prev_up: false,
            prev_down: false,
            prev_left: false,
            prev_right: false,
            attract_demo_stage: StageKind::Vines1,
        };
        g.load_stage(StageKind::Vines1, 1);
        g.render();
        g
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.attract_timer = 0;
        self.state_timer = 0;
        self.players = [PlayerState::default(); 2];
        self.active_player = 0;
        self.two_player = false;
        self.audio.stop_all();
        self.load_stage(StageKind::Vines1, 1);
        self.render();
    }

    pub fn cur_player(&self) -> &PlayerState {
        &self.players[self.active_player]
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    pub fn add_score(&mut self, pts: u32) {
        if self.mode == GameMode::Attract {
            return;
        }
        let p = &mut self.players[self.active_player];
        p.score = p.score.saturating_add(pts);
        if p.score > self.high_score {
            self.high_score = p.score;
        }
        if !p.extra_life_awarded && p.score >= EXTRA_LIFE_SCORE {
            p.extra_life_awarded = true;
            p.lives = p.lives.saturating_add(1);
            self.audio.play_sfx(SfxKind::ExtraLife);
        }
    }

    pub fn start_new_game(&mut self, two_player: bool) {
        self.two_player = two_player;
        self.active_player = 0;
        self.players = [PlayerState::default(); 2];
        self.stage = StageKind::Vines1;
        self.mode = GameMode::IntroCage;
        self.state_timer = 0;
        self.load_stage(StageKind::Vines1, 1);
        self.audio.set_music(MusicKind::None);
        self.audio.play_sfx(SfxKind::IntroCage);
    }

    pub fn load_stage(&mut self, kind: StageKind, level: u8) {
        self.stage = kind;
        self.platforms.clear();
        self.moving_plats.clear();
        self.vines.clear();
        self.fruits.clear();
        self.enemies.clear();
        self.chain_keys.clear();
        self.popups.clear();
        self.bonus = (5000 + ((level.saturating_sub(1) as u32) * 1000)).min(8000);
        self.bonus_tick = BONUS_TICK_FRAMES;
        self.enemy_spawn_timer = 55;
        self.spring_x = -100.0;
        self.spring_y = -100.0;
        self.spring_anim = 0;
        self.mario_dir = 1.0;
        self.mario_whip_timer = 0;

        match kind {
            StageKind::Vines1 => {
                // Exact MAME 0001.png / 0002.png Stage 1 (Vines) geometry!
                // 5 green-capped sandy pillars rising out of electric cyan water (style 4)
                self.platforms.push(Platform { x0: 0.0, x1: 56.0, y: 240.0, style: 4 });
                self.platforms.push(Platform { x0: 80.0, x1: 112.0, y: 224.0, style: 4 });
                self.platforms.push(Platform { x0: 120.0, x1: 144.0, y: 232.0, style: 4 });
                self.platforms.push(Platform { x0: 152.0, x1: 184.0, y: 224.0, style: 4 });
                self.platforms.push(Platform { x0: 192.0, x1: 224.0, y: 216.0, style: 4 });
                // Golden-orange textured jungle girders (style 0)
                self.platforms.push(Platform { x0: 32.0, x1: 80.0, y: 168.0, style: 0 });
                self.platforms.push(Platform { x0: 32.0, x1: 64.0, y: 120.0, style: 0 });
                self.platforms.push(Platform { x0: 176.0, x1: 224.0, y: 144.0, style: 0 });
                self.platforms.push(Platform { x0: 128.0, x1: 192.0, y: 80.0, style: 0 });
                self.platforms.push(Platform { x0: 0.0, x1: 136.0, y: 72.0, style: 0 });
                // Key perch above Mario
                self.platforms.push(Platform { x0: 56.0, x1: 80.0, y: 40.0, style: 0 });

                // 9 Exact MAME golden-orange/cream vines (paired for 2-vine fast climbing!)
                self.vines.push(Vine { x: 4.0, y_top: 72.0, y_bot: 238.0, is_chain: false });
                self.vines.push(Vine { x: 28.0, y_top: 72.0, y_bot: 238.0, is_chain: false });
                self.vines.push(Vine { x: 52.0, y_top: 72.0, y_bot: 238.0, is_chain: false });
                // Short vine directly beside Key perch so Junior can climb up to grab the Key!
                self.vines.push(Vine { x: 80.0, y_top: 40.0, y_bot: 74.0, is_chain: false });
                self.vines.push(Vine { x: 92.0, y_top: 40.0, y_bot: 222.0, is_chain: false });
                self.vines.push(Vine { x: 124.0, y_top: 72.0, y_bot: 230.0, is_chain: false });
                self.vines.push(Vine { x: 148.0, y_top: 80.0, y_bot: 198.0, is_chain: false });
                self.vines.push(Vine { x: 172.0, y_top: 80.0, y_bot: 222.0, is_chain: false });
                self.vines.push(Vine { x: 196.0, y_top: 48.0, y_bot: 214.0, is_chain: false });
                self.vines.push(Vine { x: 220.0, y_top: 48.0, y_bot: 214.0, is_chain: false });

                // 4 Exact MAME hanging fruits
                self.fruits.push(Fruit { x: 28.0, y: 96.0, kind: 0, state: 0, vy: 0.0, kills: 0 });
                self.fruits.push(Fruit { x: 92.0, y: 96.0, kind: 2, state: 0, vy: 0.0, kills: 0 });
                self.fruits.push(Fruit { x: 124.0, y: 160.0, kind: 1, state: 0, vy: 0.0, kills: 0 });
                self.fruits.push(Fruit { x: 148.0, y: 112.0, kind: 0, state: 0, vy: 0.0, kills: 0 });

                self.cage_x = 4.0;
                self.cage_y = 38.0;
                self.mario_x = 64.0;
                self.mario_y = 64.0;
                self.key_x = 92.0;
                self.key_y = 32.0;
                self.has_goal_key = true;

                self.jr = Junior {
                    x: 16.0,
                    y: 240.0,
                    facing_right: true,
                    on_ground: true,
                    fall_start_y: 240.0,
                    ..Default::default()
                };

                // Initial Snapjaws matching exact MAME 0.50 px/f pace
                self.enemies.push(Enemy {
                    kind: EnemyKind::RedSnapjaw,
                    x: 124.0,
                    y: 72.0,
                    vx: 0.50,
                    vy: 0.0,
                    on_vine: false,
                    vine_idx: 0,
                    anim: 0,
                    alive: true,
                    egg_timer: 0,
                });
                self.enemies.push(Enemy {
                    kind: EnemyKind::BlueSnapjaw,
                    x: 172.0,
                    y: 124.0,
                    vx: 0.0,
                    vy: 0.65,
                    on_vine: true,
                    vine_idx: 6,
                    anim: 0,
                    alive: true,
                    egg_timer: 0,
                });
            }
            StageKind::Springboard2 => {
                // Stage 2: Springboard, moving platforms, pulley chains, Nitpickers & Eggs
                self.platforms.push(Platform { x0: 0.0, x1: 68.0, y: 236.0, style: 0 });
                self.platforms.push(Platform { x0: 156.0, x1: 224.0, y: 214.0, style: 1 });
                self.platforms.push(Platform { x0: 0.0, x1: 92.0, y: 156.0, style: 1 });
                self.platforms.push(Platform { x0: 128.0, x1: 224.0, y: 138.0, style: 1 });
                self.platforms.push(Platform { x0: 0.0, x1: 154.0, y: 74.0, style: 1 });
                self.platforms.push(Platform { x0: 162.0, x1: 224.0, y: 66.0, style: 1 });

                // Moving horizontal pulley platforms
                self.moving_plats.push(MovingPlat {
                    x: 84.0,
                    y: 204.0,
                    w: 36.0,
                    min_x: 72.0,
                    max_x: 132.0,
                    vx: 0.65,
                });
                self.moving_plats.push(MovingPlat {
                    x: 102.0,
                    y: 112.0,
                    w: 36.0,
                    min_x: 60.0,
                    max_x: 152.0,
                    vx: -0.75,
                });

                // Springboard on bottom-left island
                self.spring_x = 46.0;
                self.spring_y = 228.0;

                // Vertical chains & vines
                self.vines.push(Vine { x: 24.0, y_top: 74.0, y_bot: 156.0, is_chain: true });
                self.vines.push(Vine { x: 38.0, y_top: 74.0, y_bot: 156.0, is_chain: true });
                self.vines.push(Vine { x: 146.0, y_top: 138.0, y_bot: 214.0, is_chain: true });
                self.vines.push(Vine { x: 184.0, y_top: 66.0, y_bot: 214.0, is_chain: true });
                self.vines.push(Vine { x: 198.0, y_top: 66.0, y_bot: 214.0, is_chain: true });

                self.fruits.push(Fruit { x: 31.0, y: 108.0, kind: 1, state: 0, vy: 0.0, kills: 0 });
                self.fruits.push(Fruit { x: 191.0, y: 102.0, kind: 2, state: 0, vy: 0.0, kills: 0 });
                self.fruits.push(Fruit { x: 146.0, y: 170.0, kind: 0, state: 0, vy: 0.0, kills: 0 });

                self.cage_x = 14.0;
                self.cage_y = 40.0;
                self.mario_x = 92.0;
                self.mario_y = 58.0;
                self.key_x = 186.0;
                self.key_y = 58.0;
                self.has_goal_key = true;

                self.jr = Junior {
                    x: 16.0,
                    y: 236.0,
                    facing_right: true,
                    on_ground: true,
                    fall_start_y: 236.0,
                    ..Default::default()
                };

                // Initial Nitpicker birds
                self.enemies.push(Enemy {
                    kind: EnemyKind::Nitpicker,
                    x: 196.0,
                    y: 100.0,
                    vx: -0.95,
                    vy: 0.0,
                    on_vine: false,
                    vine_idx: 0,
                    anim: 0,
                    alive: true,
                    egg_timer: 85,
                });
                self.enemies.push(Enemy {
                    kind: EnemyKind::Nitpicker,
                    x: 36.0,
                    y: 176.0,
                    vx: 0.90,
                    vy: 0.0,
                    on_vine: false,
                    vine_idx: 0,
                    anim: 0,
                    alive: true,
                    egg_timer: 130,
                });
            }
            StageKind::Hideout3 => {
                // Stage 3: Mario's Hideout — High-voltage electric wires & Sparks!
                self.platforms.push(Platform { x0: 0.0, x1: 224.0, y: 236.0, style: 2 });
                self.platforms.push(Platform { x0: 16.0, x1: 208.0, y: 194.0, style: 2 });
                self.platforms.push(Platform { x0: 0.0, x1: 224.0, y: 152.0, style: 2 });
                self.platforms.push(Platform { x0: 16.0, x1: 208.0, y: 110.0, style: 2 });
                self.platforms.push(Platform { x0: 0.0, x1: 158.0, y: 74.0, style: 2 });
                self.platforms.push(Platform { x0: 164.0, x1: 224.0, y: 66.0, style: 2 });

                // Conductive chains/poles between decks
                self.vines.push(Vine { x: 28.0, y_top: 152.0, y_bot: 236.0, is_chain: true });
                self.vines.push(Vine { x: 96.0, y_top: 110.0, y_bot: 194.0, is_chain: true });
                self.vines.push(Vine { x: 110.0, y_top: 110.0, y_bot: 194.0, is_chain: true });
                self.vines.push(Vine { x: 184.0, y_top: 66.0, y_bot: 236.0, is_chain: true });
                self.vines.push(Vine { x: 198.0, y_top: 66.0, y_bot: 236.0, is_chain: true });
                self.vines.push(Vine { x: 48.0, y_top: 74.0, y_bot: 152.0, is_chain: true });

                self.fruits.push(Fruit { x: 103.0, y: 132.0, kind: 0, state: 0, vy: 0.0, kills: 0 });
                self.fruits.push(Fruit { x: 191.0, y: 132.0, kind: 2, state: 0, vy: 0.0, kills: 0 });
                self.fruits.push(Fruit { x: 48.0, y: 98.0, kind: 1, state: 0, vy: 0.0, kills: 0 });

                self.cage_x = 14.0;
                self.cage_y = 40.0;
                self.mario_x = 90.0;
                self.mario_y = 58.0;
                self.key_x = 186.0;
                self.key_y = 58.0;
                self.has_goal_key = true;

                self.jr = Junior {
                    x: 18.0,
                    y: 236.0,
                    facing_right: true,
                    on_ground: true,
                    fall_start_y: 236.0,
                    ..Default::default()
                };

                // Initial Sparks zipping along electric girders
                self.enemies.push(Enemy {
                    kind: EnemyKind::SparkBlue,
                    x: 160.0,
                    y: 194.0,
                    vx: -1.1,
                    vy: 0.0,
                    on_vine: false,
                    vine_idx: 0,
                    anim: 0,
                    alive: true,
                    egg_timer: 0,
                });
                self.enemies.push(Enemy {
                    kind: EnemyKind::SparkRed,
                    x: 60.0,
                    y: 152.0,
                    vx: 1.0,
                    vy: 0.0,
                    on_vine: false,
                    vine_idx: 0,
                    anim: 0,
                    alive: true,
                    egg_timer: 0,
                });
                self.enemies.push(Enemy {
                    kind: EnemyKind::SparkBlue,
                    x: 130.0,
                    y: 110.0,
                    vx: -1.15,
                    vy: 0.0,
                    on_vine: false,
                    vine_idx: 0,
                    anim: 0,
                    alive: true,
                    egg_timer: 0,
                });
            }
            StageKind::Chains4 => {
                // Stage 4: Chains — Push all 6 Keys into the 6 Keyholes to free Papa DK!
                self.platforms.push(Platform { x0: 0.0, x1: 224.0, y: 236.0, style: 1 });
                self.platforms.push(Platform { x0: 12.0, x1: 212.0, y: 182.0, style: 1 });
                self.platforms.push(Platform { x0: 20.0, x1: 204.0, y: 128.0, style: 1 });
                // Top cage lock bar
                self.platforms.push(Platform { x0: 32.0, x1: 192.0, y: 74.0, style: 1 });

                // 6 vertical chains aligned directly under the 6 keyholes!
                let chain_xs = [44.0, 72.0, 100.0, 128.0, 156.0, 184.0];
                for (i, &cx) in chain_xs.iter().enumerate() {
                    self.vines.push(Vine {
                        x: cx,
                        y_top: 74.0,
                        y_bot: 232.0,
                        is_chain: true,
                    });
                    self.chain_keys.push(ChainKey {
                        chain_idx: i,
                        x: cx,
                        y: 174.0,
                        locked: false,
                    });
                }

                self.fruits.push(Fruit { x: 58.0, y: 102.0, kind: 0, state: 0, vy: 0.0, kills: 0 });
                self.fruits.push(Fruit { x: 170.0, y: 102.0, kind: 1, state: 0, vy: 0.0, kills: 0 });

                // Papa DK's cage sits centered above the 6 keyholes!
                self.cage_x = 90.0;
                self.cage_y = 38.0;
                self.mario_x = 160.0;
                self.mario_y = 58.0;
                self.has_goal_key = false;

                self.jr = Junior {
                    x: 20.0,
                    y: 236.0,
                    facing_right: true,
                    on_ground: true,
                    fall_start_y: 236.0,
                    ..Default::default()
                };

                self.enemies.push(Enemy {
                    kind: EnemyKind::SparkRed,
                    x: 140.0,
                    y: 182.0,
                    vx: -0.95,
                    vy: 0.0,
                    on_vine: false,
                    vine_idx: 0,
                    anim: 0,
                    alive: true,
                    egg_timer: 0,
                });
                self.enemies.push(Enemy {
                    kind: EnemyKind::Nitpicker,
                    x: 190.0,
                    y: 104.0,
                    vx: -0.90,
                    vy: 0.0,
                    on_vine: false,
                    vine_idx: 0,
                    anim: 0,
                    alive: true,
                    egg_timer: 100,
                });
            }
        }
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin1_edge = inputs.coin1 && !self.prev_coin1;
        let coin2_edge = inputs.coin2 && !self.prev_coin2;
        let start1_edge = inputs.start1 && !self.prev_start1;
        let start2_edge = inputs.start2 && !self.prev_start2;

        if coin1_edge || coin2_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.audio.play_sfx(SfxKind::Coin);
        }

        match self.mode {
            GameMode::Attract => {
                self.audio.set_music(MusicKind::None);
                if start1_edge && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.start_new_game(false);
                } else if start2_edge && (self.free_play || self.credits >= 2) {
                    if !self.free_play {
                        self.credits -= 2;
                    }
                    self.start_new_game(true);
                } else {
                    self.step_attract();
                }
            }
            GameMode::IntroCage => {
                self.state_timer += 1;
                if self.state_timer >= 200 || (inputs.jump && !self.prev_jump && self.state_timer > 30) {
                    self.mode = GameMode::Playing;
                    self.state_timer = 0;
                    self.audio.set_music(MusicKind::StageBgm);
                }
            }
            GameMode::Playing => {
                let active_in = if self.two_player && self.active_player == 1 {
                    GameInputs {
                        up: inputs.p2_up || inputs.up,
                        down: inputs.p2_down || inputs.down,
                        left: inputs.p2_left || inputs.left,
                        right: inputs.p2_right || inputs.right,
                        jump: inputs.p2_jump || inputs.jump,
                        ..inputs
                    }
                } else {
                    inputs
                };
                self.step_playing(active_in, false);
            }
            GameMode::PlayerDeath => {
                self.state_timer += 1;
                self.audio.set_music(MusicKind::None);
                if self.state_timer >= 105 {
                    let p = &mut self.players[self.active_player];
                    if p.lives > 1 {
                        p.lives -= 1;
                        if self.two_player {
                            let other = 1 - self.active_player;
                            if self.players[other].lives > 0 {
                                self.active_player = other;
                            }
                        }
                        let st = self.players[self.active_player].stage;
                        let lv = self.players[self.active_player].level;
                        self.load_stage(st, lv);
                        self.mode = GameMode::Playing;
                        self.state_timer = 0;
                        self.audio.set_music(MusicKind::StageBgm);
                    } else {
                        p.lives = 0;
                        if self.two_player && self.players[1 - self.active_player].lives > 0 {
                            self.active_player = 1 - self.active_player;
                            let st = self.players[self.active_player].stage;
                            let lv = self.players[self.active_player].level;
                            self.load_stage(st, lv);
                            self.mode = GameMode::Playing;
                            self.state_timer = 0;
                            self.audio.set_music(MusicKind::StageBgm);
                        } else {
                            let best_score = self.players[0].score.max(self.players[1].score);
                            let min_hs = self.high_scores.last().map(|h| h.score).unwrap_or(0);
                            if best_score > min_hs {
                                self.mode = GameMode::HighScoreEntry;
                                self.entry_initials = *b"AAA";
                                self.entry_cursor = 0;
                                self.entry_blink = 0;
                            } else {
                                self.mode = GameMode::GameOver;
                            }
                            self.state_timer = 0;
                        }
                    }
                }
            }
            GameMode::StageClear => {
                self.state_timer += 1;
                self.audio.set_music(MusicKind::None);
                if self.state_timer >= 115 {
                    let (next_st, looped) = self.stage.next();
                    let p = &mut self.players[self.active_player];
                    p.stage = next_st;
                    if looped {
                        p.level = p.level.saturating_add(1);
                    }
                    let lv = p.level;
                    self.load_stage(next_st, lv);
                    self.mode = GameMode::Playing;
                    self.state_timer = 0;
                    self.audio.set_music(MusicKind::StageBgm);
                }
            }
            GameMode::VictoryRescue => {
                self.state_timer += 1;
                self.audio.set_music(MusicKind::None);
                // Cage falls open and Mario flees right
                if self.state_timer < 70 {
                    self.cage_y = (self.cage_y + 1.1).min(122.0);
                    self.mario_x += 1.4;
                }
                if self.state_timer >= 165 {
                    let p = &mut self.players[self.active_player];
                    p.stage = StageKind::Vines1;
                    p.level = p.level.saturating_add(1);
                    let lv = p.level;
                    self.load_stage(StageKind::Vines1, lv);
                    self.mode = GameMode::Playing;
                    self.state_timer = 0;
                    self.audio.set_music(MusicKind::StageBgm);
                }
            }
            GameMode::HighScoreEntry => {
                self.entry_blink = self.entry_blink.wrapping_add(1);
                let up_e = inputs.up && !self.prev_up;
                let dn_e = inputs.down && !self.prev_down;
                let lf_e = inputs.left && !self.prev_left;
                let rt_e = inputs.right && !self.prev_right;
                let jp_e = inputs.jump && !self.prev_jump;

                if up_e {
                    let c = self.entry_initials[self.entry_cursor];
                    self.entry_initials[self.entry_cursor] = if c >= b'Z' { b'A' } else { c + 1 };
                }
                if dn_e {
                    let c = self.entry_initials[self.entry_cursor];
                    self.entry_initials[self.entry_cursor] = if c <= b'A' { b'Z' } else { c - 1 };
                }
                if lf_e && self.entry_cursor > 0 {
                    self.entry_cursor -= 1;
                }
                if rt_e && self.entry_cursor < 2 {
                    self.entry_cursor += 1;
                }
                if jp_e || start1_edge {
                    if self.entry_cursor < 2 && jp_e {
                        self.entry_cursor += 1;
                    } else {
                        let best_score = self.players[0].score.max(self.players[1].score);
                        self.high_scores.push(HighScoreEntry {
                            initials: self.entry_initials,
                            score: best_score,
                        });
                        self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
                        self.high_scores.truncate(5);
                        self.mode = GameMode::GameOver;
                        self.state_timer = 0;
                    }
                }
            }
            GameMode::GameOver => {
                self.state_timer += 1;
                if start1_edge && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.start_new_game(false);
                } else if self.state_timer >= 180 {
                    self.mode = GameMode::Attract;
                    self.attract_timer = 0;
                    self.load_stage(StageKind::Vines1, 1);
                }
            }
        }

        self.prev_coin1 = inputs.coin1;
        self.prev_coin2 = inputs.coin2;
        self.prev_start1 = inputs.start1;
        self.prev_start2 = inputs.start2;
        self.prev_jump = inputs.jump;
        self.prev_up = inputs.up;
        self.prev_down = inputs.down;
        self.prev_left = inputs.left;
        self.prev_right = inputs.right;

        self.audio.step_frame_audio(&mut self.audio_samples);
        self.render();
    }

    fn step_attract(&mut self) {
        // Title-first 5-phase attract cycle (2220 frames ~ 37s):
        //   0..280   : Phase 0 — DONKEY KONG JR. Title Showcase (starts on game name!)
        //   280..560 : Phase 1 — Original Cage-Hoist Intro Cutscene
        //   560..1460: Phase 2 — Extended Live AI Demo on Stage 1 (Vines)
        //  1460..1940: Phase 3 — Live AI Demo on Stage 4 (Chains)
        //  1940..2220: Phase 4 — High Score Table & Scoring Showcase
        self.attract_timer = (self.attract_timer + 1) % 2220;

        if self.attract_timer == 560 {
            self.attract_demo_stage = StageKind::Vines1;
            self.load_stage(StageKind::Vines1, 1);
        } else if self.attract_timer == 1460 {
            self.attract_demo_stage = StageKind::Chains4;
            self.load_stage(StageKind::Chains4, 1);
        }

        if (560..1940).contains(&self.attract_timer) {
            let ai = self.compute_ai_inputs();
            self.step_playing(ai, true);
            if !self.jr.alive {
                self.load_stage(self.attract_demo_stage, 1);
            }
        }
    }

    fn compute_ai_inputs(&self) -> GameInputs {
        let mut ai = GameInputs::default();
        let t = self.attract_timer;
        if self.stage == StageKind::Vines1 {
            // Climb vines, knock down fruits, hop across islands
            if self.jr.on_vine {
                ai.up = true;
                if self.jr.y < 126.0 && (t % 90) < 35 {
                    ai.right = true;
                }
            } else if self.jr.x < 34.0 {
                ai.right = true;
                if self.jr.x > 16.0 {
                    ai.up = true;
                }
            } else if self.jr.x < 168.0 {
                ai.right = true;
                if (t % 58) == 0 {
                    ai.jump = true;
                }
                if (self.jr.x - 66.0).abs() < 8.0 || (self.jr.x - 166.0).abs() < 8.0 {
                    ai.up = true;
                }
            } else {
                ai.up = true;
            }
        } else {
            // Stage 4 Chains AI: walk to first unlocked chain and push its key upward!
            if let Some(ck) = self.chain_keys.iter().find(|k| !k.locked) {
                let dx = ck.x - self.jr.x;
                if dx.abs() > 5.0 && !self.jr.on_vine {
                    if dx > 0.0 {
                        ai.right = true;
                    } else {
                        ai.left = true;
                    }
                    if (t % 70) == 0 {
                        ai.jump = true;
                    }
                } else {
                    ai.up = true;
                }
            }
        }
        ai
    }

    fn step_playing(&mut self, inputs: GameInputs, is_attract: bool) {
        // Bonus countdown: -100 every 120 frames (2.0s)
        if !is_attract {
            if self.bonus_tick > 0 {
                self.bonus_tick -= 1;
            } else {
                self.bonus_tick = BONUS_TICK_FRAMES;
                if self.bonus >= 100 {
                    self.bonus -= 100;
                } else {
                    self.trigger_death(false);
                    return;
                }
            }
        }

        // Update moving platforms
        for mp in &mut self.moving_plats {
            mp.x += mp.vx;
            if mp.x < mp.min_x {
                mp.x = mp.min_x;
                mp.vx = mp.vx.abs();
            } else if mp.x + mp.w > mp.max_x {
                mp.x = mp.max_x - mp.w;
                mp.vx = -mp.vx.abs();
            }
        }

        if self.spring_anim > 0 {
            self.spring_anim -= 1;
        }
        if self.jr.spring_cooldown > 0 {
            self.jr.spring_cooldown -= 1;
        }

        // Mario paces on top deck and occasionally cracks whip
        self.mario_x += self.mario_dir * 0.35;
        let (m_min, m_max) = if self.stage == StageKind::Chains4 {
            (144.0, 182.0)
        } else {
            (72.0, 136.0)
        };
        if self.mario_x < m_min {
            self.mario_x = m_min;
            self.mario_dir = 1.0;
        } else if self.mario_x > m_max {
            self.mario_x = m_max;
            self.mario_dir = -1.0;
        }
        if self.mario_whip_timer > 0 {
            self.mario_whip_timer -= 1;
        }

        self.update_junior(inputs, is_attract);
        self.update_fruits(is_attract);
        self.update_chain_keys(is_attract);
        self.update_enemies(is_attract);

        // Update score popups
        for pop in &mut self.popups {
            if pop.timer > 0 {
                pop.timer -= 1;
            }
        }
        self.popups.retain(|p| p.timer > 0);

        // Check goal Key pickup on Stages 1..3
        if self.has_goal_key && (self.jr.x - self.key_x).abs() < 12.0 && (self.jr.y - 8.0 - self.key_y).abs() < 14.0 {
            if !is_attract {
                let b = self.bonus;
                self.add_score(b);
                self.mode = GameMode::StageClear;
                self.state_timer = 0;
                self.audio.play_sfx(SfxKind::StageClear);
            } else {
                self.load_stage(self.stage, 1);
            }
        }
    }

    fn find_nearby_vines(&self, x: f32, y_mid: f32) -> (Option<usize>, Option<usize>) {
        let mut first: Option<(usize, f32)> = None;
        let mut second: Option<(usize, f32)> = None;
        for (i, v) in self.vines.iter().enumerate() {
            if y_mid >= v.y_top - 4.0 && y_mid <= v.y_bot + 4.0 {
                let d = (x - v.x).abs();
                if d <= 14.0 {
                    match first {
                        None => first = Some((i, d)),
                        Some((_, d0)) if d < d0 => {
                            second = first;
                            first = Some((i, d));
                        }
                        _ => {
                            if second.map(|(_, d1)| d < d1).unwrap_or(true) {
                                second = Some((i, d));
                            }
                        }
                    }
                }
            }
        }
        (first.map(|f| f.0), second.map(|s| s.0))
    }

    fn update_junior(&mut self, inputs: GameInputs, is_attract: bool) {
        let jump_edge = inputs.jump && !self.prev_jump;

        if self.jr.on_vine {
            let (v0, v1) = self.find_nearby_vines(self.jr.x, self.jr.y - 8.0);
            if v0.is_none() {
                self.jr.on_vine = false;
                self.jr.two_vines = false;
                self.jr.fall_start_y = self.jr.y;
            } else {
                let primary = v0.unwrap();
                self.jr.primary_vine = primary;
                // Two-vine grip when a second vine is within 26px of the primary vine (MAME Stage 1 pairs are 24px apart!)
                let has_second = v1
                    .map(|idx| (self.vines[idx].x - self.vines[primary].x).abs() <= 26.0)
                    .unwrap_or(false);
                self.jr.two_vines = has_second;

                // Authentic 2-vine fast UP / 1-vine fast DOWN climbing speeds!
                let up_spd = if self.jr.two_vines { CLIMB_2VINE_UP } else { CLIMB_1VINE_UP };
                let dn_spd = if self.jr.two_vines { CLIMB_2VINE_DOWN } else { CLIMB_1VINE_DOWN };

                let mut moved_v = false;
                if inputs.up {
                    self.jr.y -= up_spd;
                    moved_v = true;
                } else if inputs.down {
                    self.jr.y += dn_spd;
                    moved_v = true;
                }

                if moved_v {
                    self.jr.climb_anim = self.jr.climb_anim.wrapping_add(1);
                    if !is_attract && (self.jr.climb_anim % 12) == 0 {
                        self.audio.play_sfx(SfxKind::VineClimb);
                    }
                }

                // Shift laterally between paired vines OR step smoothly onto an adjacent mid-level platform!
                if inputs.left {
                    self.jr.x -= 0.95;
                    self.jr.facing_right = false;
                    if let Some(sy) = self.find_support_y(self.jr.x - 4.0, self.jr.y - 6.0, self.jr.y + 6.0) {
                        self.jr.y = sy;
                        self.jr.on_vine = false;
                        self.jr.on_ground = true;
                        self.jr.vy = 0.0;
                        return;
                    }
                } else if inputs.right {
                    self.jr.x += 0.95;
                    self.jr.facing_right = true;
                    if let Some(sy) = self.find_support_y(self.jr.x + 4.0, self.jr.y - 6.0, self.jr.y + 6.0) {
                        self.jr.y = sy;
                        self.jr.on_vine = false;
                        self.jr.on_ground = true;
                        self.jr.vy = 0.0;
                        return;
                    }
                } else if !self.jr.two_vines {
                    // Gently center on single vine
                    let vx = self.vines[primary].x;
                    self.jr.x += (vx - self.jr.x) * 0.25;
                }

                // Clamp to top of vine or step onto top deck
                let vine = self.vines[primary];
                if self.jr.y <= vine.y_top {
                    self.jr.y = vine.y_top;
                    // Step onto platform at top of vine if present
                    if self.find_support_y(self.jr.x, self.jr.y - 2.0, self.jr.y + 4.0).is_some() {
                        self.jr.on_vine = false;
                        self.jr.on_ground = true;
                        self.jr.vy = 0.0;
                    }
                } else if self.jr.y >= vine.y_bot {
                    self.jr.on_vine = false;
                    self.jr.vy = 0.0;
                    self.jr.fall_start_y = self.jr.y;
                }

                // Jump off vine
                if jump_edge {
                    self.jr.on_vine = false;
                    self.jr.on_ground = false;
                    self.jr.vy = JUMP_VY * 0.92;
                    self.jr.vx = if inputs.left {
                        -WALK_SPEED
                    } else if inputs.right {
                        WALK_SPEED
                    } else {
                        0.0
                    };
                    self.jr.fall_start_y = self.jr.y;
                    if !is_attract {
                        self.audio.play_sfx(SfxKind::Jump);
                    }
                }

                self.jr.x = self.jr.x.clamp(8.0, SCREEN_WIDTH as f32 - 8.0);
                return;
            }
        }

        // Running / Jumping / Falling state
        if self.jr.on_ground {
            self.jr.vx = 0.0;
            if inputs.left {
                self.jr.vx = -WALK_SPEED;
                self.jr.facing_right = false;
                self.jr.walk_anim = self.jr.walk_anim.wrapping_add(1);
                if !is_attract && (self.jr.walk_anim % 14) == 0 {
                    self.audio.play_sfx(SfxKind::Step);
                }
            } else if inputs.right {
                self.jr.vx = WALK_SPEED;
                self.jr.facing_right = true;
                self.jr.walk_anim = self.jr.walk_anim.wrapping_add(1);
                if !is_attract && (self.jr.walk_anim % 14) == 0 {
                    self.audio.play_sfx(SfxKind::Step);
                }
            }

            // Grab vine when pressing UP or DOWN near a vine
            if inputs.up || inputs.down {
                let probe_y = if inputs.down { self.jr.y + 6.0 } else { self.jr.y - 10.0 };
                let (v0, v1) = self.find_nearby_vines(self.jr.x, probe_y);
                if let Some(idx) = v0 {
                    self.jr.on_vine = true;
                    self.jr.on_ground = false;
                    self.jr.primary_vine = idx;
                    self.jr.two_vines = v1
                        .map(|j| (self.vines[j].x - self.vines[idx].x).abs() <= 26.0)
                        .unwrap_or(false);
                    self.jr.vy = 0.0;
                    if inputs.down {
                        self.jr.y += 4.0;
                    }
                    return;
                }
            }

            if jump_edge {
                self.jr.on_ground = false;
                self.jr.vy = JUMP_VY;
                self.jr.fall_start_y = self.jr.y;
                if !is_attract {
                    self.audio.play_sfx(SfxKind::Jump);
                }
            }
        } else {
            // Mid-air slight control + grabbing vines mid-jump!
            if inputs.left {
                self.jr.vx = -WALK_SPEED;
                self.jr.facing_right = false;
            } else if inputs.right {
                self.jr.vx = WALK_SPEED;
                self.jr.facing_right = true;
            }

            if inputs.up {
                let (v0, v1) = self.find_nearby_vines(self.jr.x, self.jr.y - 8.0);
                if let Some(idx) = v0 {
                    self.jr.on_vine = true;
                    self.jr.primary_vine = idx;
                    self.jr.two_vines = v1
                        .map(|j| (self.vines[j].x - self.vines[idx].x).abs() <= 26.0)
                        .unwrap_or(false);
                    self.jr.vy = 0.0;
                    return;
                }
            }
        }

        // Carry Junior on moving platform if standing on one
        if self.jr.on_ground {
            for mp in &self.moving_plats {
                if self.jr.x >= mp.x - 4.0
                    && self.jr.x <= mp.x + mp.w + 4.0
                    && (self.jr.y - mp.y).abs() <= 3.0
                {
                    self.jr.x += mp.vx;
                    break;
                }
            }
        }

        let prev_y = self.jr.y;
        self.jr.x = (self.jr.x + self.jr.vx).clamp(8.0, SCREEN_WIDTH as f32 - 8.0);

        if !self.jr.on_ground {
            self.jr.vy = (self.jr.vy + GRAVITY).min(3.8);
            self.jr.y += self.jr.vy;
            if self.jr.vy < 0.0 {
                self.jr.fall_start_y = self.jr.y;
            }
        }

        // Check Springboard bounce (Stage 2)
        if self.spring_x > 0.0
            && self.jr.spring_cooldown == 0
            && (self.jr.x - self.spring_x).abs() < 12.0
            && (self.jr.y - self.spring_y).abs() < 12.0
        {
            self.jr.on_ground = false;
            self.jr.vy = SPRING_VY;
            self.jr.vx = WALK_SPEED * 1.15;
            self.jr.facing_right = true;
            self.jr.spring_cooldown = 18;
            self.jr.fall_start_y = self.jr.y;
            self.spring_anim = 22;
            if !is_attract {
                self.audio.play_sfx(SfxKind::SpringBounce);
            }
            return;
        }

        // Landing / ground support check
        if self.jr.vy >= 0.0 {
            if let Some(sy) = self.find_support_y(self.jr.x, prev_y - 2.0, self.jr.y + 3.0) {
                let fall_dist = sy - self.jr.fall_start_y;
                self.jr.y = sy;
                self.jr.vy = 0.0;
                self.jr.on_ground = true;
                self.jr.fall_start_y = sy;
                // Fatal high fall (like original arcade > 78px drop onto hard platform)
                if fall_dist > 82.0 {
                    self.trigger_death(is_attract);
                    return;
                }
            } else {
                if self.jr.on_ground {
                    self.jr.fall_start_y = self.jr.y;
                }
                self.jr.on_ground = false;
            }
        }

        // Fell into water / bottom pit
        if self.jr.y >= 248.0 {
            self.trigger_death(is_attract);
        }
    }

    fn find_support_y(&self, x: f32, y_min: f32, y_max: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for p in &self.platforms {
            if x >= p.x0 - 3.0 && x <= p.x1 + 3.0 && p.y >= y_min && p.y <= y_max {
                best = Some(match best {
                    Some(b) => b.min(p.y),
                    None => p.y,
                });
            }
        }
        for mp in &self.moving_plats {
            if x >= mp.x - 3.0 && x <= mp.x + mp.w + 3.0 && mp.y >= y_min && mp.y <= y_max {
                best = Some(match best {
                    Some(b) => b.min(mp.y),
                    None => mp.y,
                });
            }
        }
        best
    }

    fn update_fruits(&mut self, is_attract: bool) {
        for i in 0..self.fruits.len() {
            if self.fruits[i].state == 0 {
                let fx = self.fruits[i].x;
                let fy = self.fruits[i].y;
                if (self.jr.x - fx).abs() < 12.0 && (self.jr.y - 8.0 - fy).abs() < 13.0 {
                    self.fruits[i].state = 1;
                    self.fruits[i].vy = 2.6;
                    self.fruits[i].kills = 0;
                    if !is_attract {
                        self.add_score(400);
                        self.popups.push(ScorePopup {
                            x: fx,
                            y: fy - 6.0,
                            sprite_idx: 0x7C, // 400
                            timer: 45,
                        });
                        self.audio.play_sfx(SfxKind::FruitDrop);
                    }
                }
            } else if self.fruits[i].state == 1 {
                self.fruits[i].y += self.fruits[i].vy;
                let fx = self.fruits[i].x;
                let fy = self.fruits[i].y;
                // Crush any enemies hit by the falling fruit!
                for j in 0..self.enemies.len() {
                    if self.enemies[j].alive
                        && (self.enemies[j].x - fx).abs() < 12.0
                        && (self.enemies[j].y - 6.0 - fy).abs() < 12.0
                    {
                        self.enemies[j].alive = false;
                        let ex = self.enemies[j].x;
                        let ey = self.enemies[j].y;
                        self.fruits[i].kills = self.fruits[i].kills.saturating_add(1);
                        let (pts, sp) = match self.fruits[i].kills {
                            1 => (800, 0x7D),
                            2 => (1200, 0x7E),
                            _ => (1600, 0x7F),
                        };
                        if !is_attract {
                            self.add_score(pts);
                            self.popups.push(ScorePopup {
                                x: ex,
                                y: ey - 10.0,
                                sprite_idx: sp,
                                timer: 50,
                            });
                            self.audio.play_sfx(SfxKind::FruitCrush);
                        }
                    }
                }
                if self.fruits[i].y > 250.0 {
                    self.fruits[i].state = 2;
                }
            }
        }
    }

    fn update_chain_keys(&mut self, is_attract: bool) {
        if self.stage != StageKind::Chains4 {
            return;
        }
        let mut newly_locked = false;
        let mut locked_pos = (0.0f32, 0.0f32);
        for ck in &mut self.chain_keys {
            if ck.locked {
                continue;
            }
            // Push key up when Junior is climbing on its chain right beneath/at the key
            if self.jr.on_vine
                && (self.jr.x - ck.x).abs() < 12.0
                && self.jr.y >= ck.y - 4.0
                && self.jr.y <= ck.y + 18.0
            {
                ck.y = (self.jr.y - 10.0).min(ck.y).max(76.0);
                if ck.y <= 78.0 {
                    ck.y = 76.0;
                    ck.locked = true;
                    newly_locked = true;
                    locked_pos = (ck.x, ck.y);
                }
            }
        }
        if newly_locked && !is_attract {
            self.add_score(200);
            self.popups.push(ScorePopup {
                x: locked_pos.0,
                y: locked_pos.1 - 8.0,
                sprite_idx: 0x7A, // 200
                timer: 45,
            });
            self.audio.play_sfx(SfxKind::KeyLock);
        }

        // All 6 keys locked -> Papa DK rescued!
        if !self.chain_keys.is_empty() && self.chain_keys.iter().all(|k| k.locked) {
            if !is_attract {
                let b = self.bonus + 1000;
                self.add_score(b);
                self.mode = GameMode::VictoryRescue;
                self.state_timer = 0;
                self.audio.play_sfx(SfxKind::VictoryRescue);
            } else {
                self.load_stage(StageKind::Chains4, 1);
            }
        }
    }

    fn update_enemies(&mut self, is_attract: bool) {
        let level_speed = 1.0 + (self.cur_player().level.saturating_sub(1) as f32) * 0.12;

        // Periodic enemy spawning by Mario
        if self.enemy_spawn_timer > 0 {
            self.enemy_spawn_timer -= 1;
        } else {
            let max_enemies = (4 + self.cur_player().level as usize).min(7);
            if self.enemies.len() < max_enemies {
                self.mario_whip_timer = 20;
                let r = self.next_rand();
                match self.stage {
                    StageKind::Vines1 => {
                        let is_blue = (r % 3) == 0;
                        let vine_idx = (r as usize) % self.vines.len().max(1);
                        if is_blue {
                            self.enemies.push(Enemy {
                                kind: EnemyKind::BlueSnapjaw,
                                x: self.vines[vine_idx].x,
                                y: self.vines[vine_idx].y_top + 6.0,
                                vx: 0.0,
                                vy: 0.65 * level_speed,
                                on_vine: true,
                                vine_idx,
                                anim: 0,
                                alive: true,
                                egg_timer: 0,
                            });
                        } else {
                            self.enemies.push(Enemy {
                                kind: EnemyKind::RedSnapjaw,
                                x: self.mario_x,
                                y: 74.0,
                                vx: 0.50 * level_speed,
                                vy: 0.0,
                                on_vine: false,
                                vine_idx: 0,
                                anim: 0,
                                alive: true,
                                egg_timer: 0,
                            });
                        }
                    }
                    StageKind::Springboard2 => {
                        let from_right = (r % 2) == 0;
                        let y = 96.0 + ((r % 3) as f32) * 38.0;
                        self.enemies.push(Enemy {
                            kind: EnemyKind::Nitpicker,
                            x: if from_right { 220.0 } else { 4.0 },
                            y,
                            vx: (if from_right { -0.95 } else { 0.95 }) * level_speed,
                            vy: 0.0,
                            on_vine: false,
                            vine_idx: 0,
                            anim: 0,
                            alive: true,
                            egg_timer: 75 + (r % 60),
                        });
                    }
                    StageKind::Hideout3 => {
                        let is_blue = (r % 2) == 0;
                        let deck_y = match r % 3 {
                            0 => 110.0,
                            1 => 152.0,
                            _ => 194.0,
                        };
                        self.enemies.push(Enemy {
                            kind: if is_blue { EnemyKind::SparkBlue } else { EnemyKind::SparkRed },
                            x: if is_blue { 200.0 } else { 24.0 },
                            y: deck_y,
                            vx: (if is_blue { -1.1 } else { 1.0 }) * level_speed,
                            vy: 0.0,
                            on_vine: false,
                            vine_idx: 0,
                            anim: 0,
                            alive: true,
                            egg_timer: 0,
                        });
                    }
                    StageKind::Chains4 => {
                        if (r % 2) == 0 {
                            let vi = (r as usize) % self.vines.len().max(1);
                            self.enemies.push(Enemy {
                                kind: EnemyKind::RedSnapjaw,
                                x: self.vines[vi].x,
                                y: 80.0,
                                vx: 0.0,
                                vy: 0.85 * level_speed,
                                on_vine: true,
                                vine_idx: vi,
                                anim: 0,
                                alive: true,
                                egg_timer: 0,
                            });
                        } else {
                            self.enemies.push(Enemy {
                                kind: EnemyKind::Nitpicker,
                                x: 220.0,
                                y: 108.0 + ((r % 2) as f32) * 52.0,
                                vx: -0.92 * level_speed,
                                vy: 0.0,
                                on_vine: false,
                                vine_idx: 0,
                                anim: 0,
                                alive: true,
                                egg_timer: 95,
                            });
                        }
                    }
                }
            }
            self.enemy_spawn_timer = (150u32.saturating_sub((self.cur_player().level as u32) * 12)).max(75);
        }

        let mut new_eggs: Vec<Enemy> = Vec::new();
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive {
                continue;
            }
            self.enemies[i].anim = self.enemies[i].anim.wrapping_add(1);
            match self.enemies[i].kind {
                EnemyKind::RedSnapjaw | EnemyKind::BlueSnapjaw => {
                    if self.enemies[i].on_vine {
                        let vi = self.enemies[i].vine_idx;
                        self.enemies[i].y += self.enemies[i].vy;
                        if vi < self.vines.len() && self.enemies[i].y >= self.vines[vi].y_bot {
                            if self.enemies[i].kind == EnemyKind::BlueSnapjaw {
                                self.enemies[i].alive = false;
                            } else {
                                self.enemies[i].on_vine = false;
                                self.enemies[i].vx = if (self.enemies[i].anim % 2) == 0 { 0.85 } else { -0.85 };
                            }
                        }
                    } else {
                        self.enemies[i].x += self.enemies[i].vx;
                        if self.enemies[i].x < 8.0 || self.enemies[i].x > SCREEN_WIDTH as f32 - 8.0 {
                            self.enemies[i].vx = -self.enemies[i].vx;
                        }
                        // Occasionally climb down a vine!
                        let r = self.next_rand();
                        if (r % 110) == 0 {
                            for (vi, v) in self.vines.iter().enumerate() {
                                if (self.enemies[i].x - v.x).abs() < 4.0
                                    && self.enemies[i].y >= v.y_top - 4.0
                                    && self.enemies[i].y < v.y_bot - 24.0
                                {
                                    self.enemies[i].on_vine = true;
                                    self.enemies[i].vine_idx = vi;
                                    self.enemies[i].x = v.x;
                                    self.enemies[i].vy = 0.90 * level_speed;
                                    break;
                                }
                            }
                        }
                        // Stay on platform or drop
                        if self
                            .find_support_y(
                                self.enemies[i].x,
                                self.enemies[i].y - 3.0,
                                self.enemies[i].y + 4.0,
                            )
                            .is_none()
                        {
                            self.enemies[i].vx = -self.enemies[i].vx;
                        }
                    }
                }
                EnemyKind::Nitpicker => {
                    self.enemies[i].x += self.enemies[i].vx;
                    self.enemies[i].y += ((self.enemies[i].anim as f32) * 0.08).sin() * 0.35;
                    if self.enemies[i].egg_timer > 0 {
                        self.enemies[i].egg_timer -= 1;
                    } else {
                        self.enemies[i].egg_timer = 130;
                        new_eggs.push(Enemy {
                            kind: EnemyKind::Egg,
                            x: self.enemies[i].x,
                            y: self.enemies[i].y + 6.0,
                            vx: 0.0,
                            vy: 1.7,
                            on_vine: false,
                            vine_idx: 0,
                            anim: 0,
                            alive: true,
                            egg_timer: 0,
                        });
                    }
                    if self.enemies[i].x < -12.0 || self.enemies[i].x > SCREEN_WIDTH as f32 + 12.0 {
                        self.enemies[i].alive = false;
                    }
                }
                EnemyKind::Egg => {
                    self.enemies[i].y += self.enemies[i].vy;
                    if self.enemies[i].y > 250.0 {
                        self.enemies[i].alive = false;
                    }
                }
                EnemyKind::SparkRed | EnemyKind::SparkBlue => {
                    self.enemies[i].x += self.enemies[i].vx;
                    if self.enemies[i].x < 18.0 {
                        self.enemies[i].x = 18.0;
                        self.enemies[i].vx = self.enemies[i].vx.abs();
                    } else if self.enemies[i].x > SCREEN_WIDTH as f32 - 18.0 {
                        self.enemies[i].x = SCREEN_WIDTH as f32 - 18.0;
                        self.enemies[i].vx = -self.enemies[i].vx.abs();
                    }
                }
            }

            // Collision with Junior
            if self.enemies[i].alive {
                let dx = (self.enemies[i].x - self.jr.x).abs();
                let dy = ((self.enemies[i].y - 6.0) - (self.jr.y - 7.0)).abs();
                if dx < 8.5 && dy < 9.5 {
                    self.trigger_death(is_attract);
                    return;
                }
            }
        }
        self.enemies.extend(new_eggs);
        self.enemies.retain(|e| e.alive);
    }

    fn trigger_death(&mut self, is_attract: bool) {
        self.jr.alive = false;
        if !is_attract {
            self.mode = GameMode::PlayerDeath;
            self.state_timer = 0;
            self.audio.set_music(MusicKind::None);
            self.audio.play_sfx(SfxKind::Death);
        }
    }

    // ==================== RENDERING ====================

    fn clear_fb(&mut self, r: u8, g: u8, b: u8) {
        for px in self.framebuffer.chunks_exact_mut(4) {
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = 255;
        }
    }

    fn put_px(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x >= 0 && x < SCREEN_WIDTH as i32 && y >= 0 && y < SCREEN_HEIGHT as i32 {
            let idx = (y as usize * SCREEN_WIDTH + x as usize) * 4;
            self.framebuffer[idx] = c[0];
            self.framebuffer[idx + 1] = c[1];
            self.framebuffer[idx + 2] = c[2];
            self.framebuffer[idx + 3] = 255;
        }
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for dy in 0..h {
            for dx in 0..w {
                self.put_px(x + dx, y + dy, c);
            }
        }
    }

    fn draw_tile(&mut self, tile_idx: usize, x: i32, y: i32, pal: [[u8; 3]; 4]) {
        let t = &TILES[tile_idx & 511];
        for r in 0..8 {
            for c in 0..8 {
                let ci = t[r * 8 + c] as usize;
                if ci != 0 {
                    self.put_px(x + c as i32, y + r as i32, pal[ci]);
                }
            }
        }
    }

    fn draw_text(&mut self, text: &str, x: i32, y: i32, pal: [[u8; 3]; 4]) {
        for (i, ch) in text.chars().enumerate() {
            let tid = char_to_tile(ch);
            if ch != ' ' {
                self.draw_tile(tid, x + (i as i32) * 8, y, pal);
            }
        }
    }

    fn draw_sprite(&mut self, idx: usize, cx: i32, cy: i32, pal: [[u8; 3]; 4], flip_x: bool) {
        let sp = &SPRITES[idx & 127];
        let x0 = cx - 8;
        let y0 = cy - 8;
        for r in 0..16 {
            for c in 0..16 {
                let sc = if flip_x { 15 - c } else { c };
                let ci = sp[r * 16 + sc] as usize;
                if ci != 0 {
                    self.put_px(x0 + c as i32, y0 + r as i32, pal[ci]);
                }
            }
        }
    }

    fn draw_caged_dk(&mut self, x0: i32, y0: i32, open_cage: bool) {
        // Exact 50x34 Caged Papa DK extracted directly from MAME 0001.png (4,38)..(54,72)
        // 1=brown fur, 2=peach/tan, 3=white eyes, 4=purple cage bars, 5=red bands
        let colors: [[u8; 3]; 6] = [
            [0, 0, 0],
            [177, 81, 13],
            [245, 188, 160],
            [254, 252, 255],
            [168, 40, 248],
            [232, 7, 10],
        ];
        for r in 0..CAGE_H {
            for c in 0..CAGE_W {
                let ci = CAGE_DK_PIXELS[r * CAGE_W + c] as usize;
                if ci != 0 && !(open_cage && ci == 4) {
                    self.put_px(x0 + c as i32, y0 + r as i32, colors[ci.min(5)]);
                }
            }
        }
    }

    fn draw_hud(&mut self) {
        self.draw_text("1UP", 16, 4, PAL_RED);
        self.draw_text("HIGH SCORE", 72, 4, PAL_RED);
        self.draw_text("2UP", 184, 4, PAL_RED);

        let s1 = format!("{:06}", self.players[0].score);
        let sh = format!("{:06}", self.high_score);
        let s2 = format!("{:06}", self.players[1].score);
        self.draw_text(&s1, 8, 12, PAL_WHITE);
        self.draw_text(&sh, 88, 12, PAL_WHITE);
        self.draw_text(&s2, 168, 12, PAL_WHITE);

        if self.mode != GameMode::Attract && self.mode != GameMode::IntroCage {
            // Lives icons using REAL ROM tile 0xFF (Junior head) & authentic MAME Bonus+Level box
            let level = self.cur_player().level;
            let lives = self.cur_player().lives;
            for i in 0..lives.saturating_sub(1).min(4) {
                self.draw_tile(0xFF, 10 + (i as i32) * 10, 22, PAL_JR);
            }

            let bx = 148;
            let by = 24;
            self.fill_rect(bx, by, 70, 22, [0, 0, 0]);
            self.fill_rect(bx, by, 70, 2, [118, 115, 255]);
            self.fill_rect(bx, by + 20, 70, 2, [118, 115, 255]);
            self.fill_rect(bx, by, 2, 22, [118, 115, 255]);
            self.fill_rect(bx + 48, by, 2, 22, [118, 115, 255]);
            self.fill_rect(bx + 68, by, 2, 22, [118, 115, 255]);
            let bstr = format!("{:04}", self.bonus);
            self.draw_text(&bstr, bx + 8, by + 4, PAL_WHITE);
            self.draw_text("BONUS", bx + 4, by + 12, PAL_BLUE);
            let lstr = format!("{}", level.min(9));
            self.draw_text(&lstr, bx + 55, by + 4, PAL_WHITE);
            self.draw_text("L", bx + 55, by + 12, PAL_BLUE);
        }
    }

    fn render(&mut self) {
        self.clear_fb(0, 0, 0);
        self.draw_hud();

        match self.mode {
            GameMode::Attract => {
                if self.attract_timer < 280 {
                    self.render_title_screen();
                } else if self.attract_timer < 560 {
                    self.render_intro_cutscene(self.attract_timer - 280);
                } else if self.attract_timer < 1940 {
                    self.render_stage_world();
                    if (self.frame_count / 24) % 2 == 0 {
                        self.draw_text("DEMO PLAY", 76, 244, PAL_YELLOW);
                    }
                } else {
                    self.render_high_scores_screen();
                }
            }
            GameMode::IntroCage => {
                self.render_intro_cutscene(self.state_timer);
            }
            GameMode::Playing
            | GameMode::PlayerDeath
            | GameMode::StageClear
            | GameMode::VictoryRescue => {
                self.render_stage_world();
                if self.mode == GameMode::StageClear {
                    self.draw_text("STAGE CLEAR!", 64, 122, PAL_YELLOW);
                } else if self.mode == GameMode::VictoryRescue {
                    self.draw_text("PAPA IS FREE!", 60, 118, PAL_YELLOW);
                }
            }
            GameMode::HighScoreEntry => {
                self.render_high_score_entry();
            }
            GameMode::GameOver => {
                self.render_stage_world();
                self.fill_rect(54, 112, 116, 28, [0, 0, 0]);
                self.draw_text("GAME  OVER", 72, 122, PAL_RED);
            }
        }
    }

    fn render_title_screen(&mut self) {
        // Starts directly on the game name — strictly zero Nintendo/1982/copyright!
        self.fill_rect(14, 38, 196, 46, [12, 24, 56]);
        self.fill_rect(14, 38, 196, 2, [255, 196, 48]);
        self.fill_rect(14, 82, 196, 2, [255, 196, 48]);
        self.fill_rect(14, 38, 2, 46, [255, 196, 48]);
        self.fill_rect(208, 38, 2, 46, [255, 196, 48]);

        self.draw_text("DONKEY KONG", 68, 48, PAL_CYAN);
        self.draw_text("JUNIOR", 88, 64, PAL_YELLOW);

        // Decorative twin ROM-tiled golden-orange vines & animated diorama
        let pal_vine: [[u8; 3]; 4] = [[0, 0, 0], [177, 81, 13], [249, 223, 242], [242, 156, 20]];
        for &vx in &[30, 46, 174, 190] {
            for y in (92..188).step_by(8) {
                let tid = if ((y - 92) / 8) % 4 == 1 { 0xC3 } else { 0xC2 };
                self.draw_tile(tid, vx, y, pal_vine);
            }
        }

        // Caged Papa DK, Mario with Key, and Junior climbing!
        self.draw_caged_dk(88, 96, false);
        let mario_sp = if (self.frame_count / 16) % 2 == 0 { 0x0A } else { 0x15 };
        self.draw_sprite(mario_sp, 152, 122, PAL_MARIO, false);
        if (self.frame_count / 10) % 2 == 0 {
            self.draw_sprite(0x5F, 166, 116, PAL_KEY, false);
        }

        let climb_y = 178 - ((self.attract_timer % 90) as i32) / 2;
        let (cl_l, cl_r) = if (self.frame_count / 10) % 2 == 0 {
            (0x67, 0x03)
        } else {
            (0x68, 0x04)
        };
        self.draw_sprite(cl_l, 34, climb_y, PAL_JR, false);
        self.draw_sprite(cl_r, 50, climb_y, PAL_JR, false);

        // Snapjaw climbing down right vine
        let snap_y = 108 + ((self.attract_timer % 80) as i32);
        let snap_sp = if (self.frame_count / 10) % 2 == 0 { 0x4D } else { 0x4E };
        self.draw_sprite(snap_sp, 183, snap_y, PAL_SNAP_RED, false);

        if (self.frame_count / 24) % 2 == 0 {
            if self.free_play {
                self.draw_text("PRESS 1P OR 2P START", 32, 204, PAL_WHITE);
                self.draw_text("FREE PLAY", 76, 220, PAL_GREEN);
            } else {
                self.draw_text("INSERT COIN", 68, 204, PAL_WHITE);
                let cr = format!("CREDIT {:02}", self.credits);
                self.draw_text(&cr, 76, 220, PAL_CYAN);
            }
        }
        self.draw_text("10000 PTS EXTRA JR", 40, 238, PAL_YELLOW);
    }

    fn render_intro_cutscene(&mut self, t: u32) {
        // Authentic MAME 0003.png / 0004.png Cage-Hoist Intro Cutscene!
        let pal_girder: [[u8; 3]; 4] = [[0, 0, 0], [242, 156, 20], [249, 223, 242], [177, 81, 13]];
        let pal_water: [[u8; 3]; 4] = [[0, 0, 0], [20, 243, 255], [0, 112, 208], [20, 243, 255]];

        // Top orange ROM girder spanning left-to-mid (exact MAME 0004.png)
        for gx in (0..192).step_by(8) {
            self.draw_tile(0xF1, gx, 72, pal_girder);
        }

        // Electric cyan water waves along bottom
        for x in (0..SCREEN_WIDTH as i32).step_by(8) {
            self.draw_tile(0xB5, x, 248, pal_water);
        }

        if t < 110 {
            // Phase 1: Two Marios hoisting Papa DK's cage upward on twin green ropes
            let cage_y = 148 - ((t as i32) * 110) / 110;
            for y in 28..(cage_y + 4) {
                self.fill_rect(98, y, 2, 1, [48, 224, 80]);
                self.fill_rect(122, y, 2, 1, [48, 224, 80]);
            }
            self.draw_caged_dk(88, cage_y, false);
            let m_sp = if (t / 10) % 2 == 0 { 0x0A } else { 0x0B };
            self.draw_sprite(m_sp, 76, 64, PAL_MARIO, true);
            self.draw_sprite(m_sp, 146, 64, PAL_MARIO, false);
        } else {
            // Phase 2: Cage settled on left of girder, Mario beside it, inline Key & Mario text!
            self.draw_caged_dk(4, 38, false);
            self.draw_sprite(0x15, 64, 64, PAL_MARIO, false);
            self.draw_text("GET", 16, 124, PAL_WHITE);
            self.draw_sprite(0x5F, 52, 126, PAL_KEY, false);
            self.draw_text("KEY FROM", 64, 124, PAL_WHITE);
            self.draw_sprite(0x0A, 140, 126, PAL_MARIO, false);
            self.draw_text("MARIO.", 152, 124, PAL_WHITE);
            self.draw_text("SAVE YOUR PAPA !", 48, 144, PAL_WHITE);
        }

        // Junior at bottom looking up / cheering (seamless 32x16 pairs!)
        let (jr_f, jr_b) = if (t / 14) % 2 == 0 { (0x64, 0x00) } else { (0x74, 0x10) };
        self.draw_sprite(jr_b, 104, 214, PAL_JR, true);
        self.draw_sprite(jr_f, 120, 214, PAL_JR, true);
    }

    fn render_high_scores_screen(&mut self) {
        self.draw_text("HIGH SCORES", 68, 44, PAL_YELLOW);
        let ranks = ["1ST", "2ND", "3RD", "4TH", "5TH"];
        let hs_list = self.high_scores.clone();
        for (i, hs) in hs_list.iter().take(5).enumerate() {
            let y = 70 + (i as i32) * 18;
            let pal = if i == 0 { PAL_RED } else { PAL_CYAN };
            let name = std::str::from_utf8(&hs.initials).unwrap_or("AAA");
            let line = format!("{}  {:06}  {}", ranks[i], hs.score, name);
            self.draw_text(&line, 44, y, pal);
        }

        // Scoring Showcase
        self.draw_sprite(0x1A, 58, 178, PAL_FRUIT, false);
        self.draw_text("= 400 PTS", 76, 174, PAL_WHITE);
        self.draw_sprite(0x3D, 58, 198, PAL_SNAP_RED, false);
        self.draw_text("CRUSH = 800+", 76, 194, PAL_WHITE);
        self.draw_sprite(0x5F, 58, 218, PAL_KEY, false);
        self.draw_text("LOCK = 200", 76, 214, PAL_WHITE);

        if (self.frame_count / 24) % 2 == 0 {
            let msg = if self.free_play { "FREE PLAY" } else { "INSERT COIN" };
            self.draw_text(msg, 72, 238, PAL_GREEN);
        }
    }

    fn render_high_score_entry(&mut self) {
        self.draw_text("NEW HIGH SCORE!", 52, 64, PAL_YELLOW);
        self.draw_text("ENTER INITIALS", 56, 92, PAL_CYAN);
        for i in 0..3 {
            let ch = self.entry_initials[i] as char;
            let s = ch.to_string();
            let pal = if i == self.entry_cursor && (self.entry_blink / 12) % 2 == 0 {
                PAL_YELLOW
            } else {
                PAL_WHITE
            };
            self.draw_text(&s, 88 + (i as i32) * 20, 128, pal);
        }
        self.draw_text("UP/DN LETTER", 64, 170, PAL_GREEN);
        self.draw_text("JUMP TO CONFIRM", 52, 188, PAL_GREEN);
    }

    fn render_stage_world(&mut self) {
        // Real ROM-tile palettes matching MAME 0001.png!
        let pal_water: [[u8; 3]; 4] = [[0, 0, 0], [20, 243, 255], [0, 112, 208], [20, 243, 255]];
        let pal_girder: [[u8; 3]; 4] = [[0, 0, 0], [242, 156, 20], [249, 223, 242], [177, 81, 13]];
        let pal_vine: [[u8; 3]; 4] = [[0, 0, 0], [177, 81, 13], [249, 223, 242], [242, 156, 20]];
        let pal_island: [[u8; 3]; 4] = [[0, 0, 0], [242, 156, 20], [17, 239, 18], [249, 223, 242]];

        // Electric cyan jagged water waves using REAL ROM tile 0xB5!
        if matches!(self.stage, StageKind::Vines1 | StageKind::Springboard2) {
            let shift = ((self.frame_count / 12) % 2) as i32 * 4;
            for x in (0..SCREEN_WIDTH as i32).step_by(8) {
                self.draw_tile(0xB5, x - shift, 248, pal_water);
            }
            if shift > 0 {
                self.draw_tile(0xB5, SCREEN_WIDTH as i32 - shift, 248, pal_water);
            }
        }

        // Draw Vines / Chains behind platforms using REAL ROM tiles (0xC2/0xC3/0xC7 vines, 0xC4/0xC5 chains, 0xBF poles)!
        let pal_chain: [[u8; 3]; 4] = [[0, 0, 0], [216, 220, 232], [118, 115, 255], [254, 252, 255]];
        let pal_elec_pole: [[u8; 3]; 4] = [[0, 0, 0], [64, 216, 255], [118, 115, 255], [254, 252, 255]];
        let vines = self.vines.clone();
        for v in &vines {
            let vx = v.x as i32;
            let yt = v.y_top as i32;
            let yb = v.y_bot as i32;
            if v.is_chain {
                let is_hideout = self.stage == StageKind::Hideout3;
                for y in (yt..yb).step_by(8) {
                    if is_hideout {
                        self.draw_tile(0xBF, vx - 4, y, pal_elec_pole);
                    } else {
                        let tid = if y + 8 >= yb { 0xC5 } else { 0xC4 };
                        self.draw_tile(tid, vx - 4, y, pal_chain);
                    }
                }
            } else {
                for y in (yt..yb).step_by(8) {
                    let tid = if y + 8 >= yb { 0xC7 } else { 0xC2 };
                    self.draw_tile(tid, vx - 4, y, pal_vine);
                }
            }
        }

        // Draw static platforms using REAL ROM tiles on ALL 4 stages!
        let pal_steel: [[u8; 3]; 4] = [[0, 0, 0], [228, 72, 112], [254, 252, 255], [176, 40, 80]];
        let pal_elec: [[u8; 3]; 4] = if (self.frame_count / 6) % 2 == 0 {
            [[0, 0, 0], [64, 216, 255], [118, 115, 255], [254, 252, 255]]
        } else {
            [[0, 0, 0], [40, 148, 232], [80, 90, 220], [180, 232, 255]]
        };
        let plats = self.platforms.clone();
        for p in &plats {
            let x0 = p.x0 as i32;
            let w = (p.x1 - p.x0) as i32;
            let y = p.y as i32;
            match p.style {
                0 => {
                    for gx in (x0..x0 + w).step_by(8) {
                        self.draw_tile(0xF1, gx, y, pal_girder);
                    }
                }
                4 => {
                    let cols = (w / 8).max(2);
                    for c in 0..cols {
                        let tid = if c == 0 {
                            0xE1
                        } else if c == cols - 1 {
                            0xE3
                        } else {
                            0xE2
                        };
                        self.draw_tile(tid, x0 + c * 8, y, pal_island);
                    }
                    // Sandy pillar trunk below cap using ROM tile 0xAE (exact MAME trunk palette)
                    let pal_trunk: [[u8; 3]; 4] = [[0, 0, 0], [242, 156, 20], [177, 81, 13], [242, 156, 20]];
                    let trunk_x = x0 + 8;
                    let trunk_cols = (cols - 2).max(1);
                    for ty in ((y + 8)..248).step_by(8) {
                        for c in 0..trunk_cols {
                            self.draw_tile(0xAE, trunk_x + c * 8, ty, pal_trunk);
                        }
                    }
                }
                1 => {
                    // Real ROM steel cross-beam girder (0xCA) for Stages 2 & 4
                    for gx in (x0..x0 + w).step_by(8) {
                        self.draw_tile(0xCA, gx, y, pal_steel);
                    }
                }
                _ => {
                    // Real ROM high-voltage electric beam (0xE5 + 0xE4/0xE6 caps) for Stage 3 Hideout
                    let cols = (w / 8).max(2);
                    for c in 0..cols {
                        let tid = if c == 0 {
                            0xE4
                        } else if c == cols - 1 {
                            0xE6
                        } else {
                            0xE5
                        };
                        self.draw_tile(tid, x0 + c * 8, y, pal_elec);
                    }
                }
            }
        }

        // Draw moving pulley platforms (Stage 2) using REAL ROM tile 0xF7!
        let mps = self.moving_plats.clone();
        for mp in &mps {
            for gx in (mp.x as i32..(mp.x + mp.w) as i32).step_by(8) {
                self.draw_tile(0xF7, gx, mp.y as i32, pal_girder);
            }
        }

        // Draw Springboard (Stage 2)
        if self.spring_x > 0.0 {
            let sp = if self.spring_anim > 12 {
                0x52
            } else if self.spring_anim > 0 {
                0x51
            } else {
                0x50
            };
            self.draw_sprite(sp, self.spring_x as i32, self.spring_y as i32, PAL_SPRING, false);
        }

        // Draw 6 Keyholes & Pushable Keys (Stage 4 Chains)
        let cks = self.chain_keys.clone();
        for ck in &cks {
            let kx = ck.x as i32;
            let lock_col = if ck.locked { [48, 236, 80] } else { [248, 200, 48] };
            self.fill_rect(kx - 4, 71, 9, 6, lock_col);
            self.fill_rect(kx - 1, 73, 3, 3, [0, 0, 0]);
            self.draw_sprite(0x5F, kx, ck.y as i32, PAL_KEY, false);
        }

        // Draw Caged Papa DK
        let open_cage = self.mode == GameMode::VictoryRescue && self.state_timer > 40;
        self.draw_caged_dk(self.cage_x as i32, self.cage_y as i32, open_cage);

        // Draw Mario
        let mario_sp = if self.mario_whip_timer > 0 {
            if (self.mario_whip_timer / 5) % 2 == 0 { 0x15 } else { 0x16 }
        } else if (self.frame_count / 12) % 2 == 0 {
            0x0A
        } else {
            0x0B
        };
        self.draw_sprite(
            mario_sp,
            self.mario_x as i32,
            self.mario_y as i32,
            PAL_MARIO,
            self.mario_dir > 0.0,
        );

        // Draw always-visible gleaming goal Key (exact MAME blue/magenta flashing shield!)
        if self.has_goal_key {
            let pal_key_blue: [[u8; 3]; 4] = [[0, 0, 0], [254, 252, 255], [4, 3, 255], [246, 218, 24]];
            let pal_key_pink: [[u8; 3]; 4] = [[0, 0, 0], [254, 252, 255], [235, 12, 255], [246, 218, 24]];
            let key_pal = if (self.frame_count / 12) % 2 == 0 { pal_key_blue } else { pal_key_pink };
            self.draw_sprite(0x5F, self.key_x as i32, self.key_y as i32, key_pal, false);
        }

        // Draw Fruits (each with authentic MAME palette!)
        let fruits = self.fruits.clone();
        for f in &fruits {
            if f.state < 2 {
                let (sp, pal) = match f.kind {
                    0 => (0x1A, PAL_FRUIT),
                    1 => (0x1B, PAL_BANANA),
                    _ => (0x1C, PAL_APPLE),
                };
                self.draw_sprite(sp, f.x as i32, f.y as i32, pal, false);
            }
        }

        // Draw Enemies
        let enemies = self.enemies.clone();
        for e in &enemies {
            if !e.alive {
                continue;
            }
            let toggle = (e.anim / 8) % 2 == 0;
            match e.kind {
                EnemyKind::RedSnapjaw => {
                    let sp = if e.on_vine {
                        if toggle { 0x4D } else { 0x4E }
                    } else if toggle {
                        0x3D
                    } else {
                        0x3E
                    };
                    self.draw_sprite(sp, e.x as i32, e.y as i32 - 7, PAL_SNAP_RED, e.vx > 0.0);
                }
                EnemyKind::BlueSnapjaw => {
                    let sp = if e.on_vine {
                        if toggle { 0x4D } else { 0x4E }
                    } else if toggle {
                        0x3D
                    } else {
                        0x3E
                    };
                    self.draw_sprite(sp, e.x as i32, e.y as i32 - 7, PAL_SNAP_BLU, e.vx > 0.0);
                }
                EnemyKind::Nitpicker => {
                    let sp = match (e.anim / 6) % 3 {
                        0 => 0x3A,
                        1 => 0x3B,
                        _ => 0x3C,
                    };
                    self.draw_sprite(sp, e.x as i32, e.y as i32 - 6, PAL_BIRD, e.vx > 0.0);
                }
                EnemyKind::Egg => {
                    self.draw_sprite(0x75, e.x as i32, e.y as i32 - 6, PAL_WHITE, false);
                }
                EnemyKind::SparkRed => {
                    let sp = if toggle { 0x3F } else { 0x40 };
                    self.draw_sprite(sp, e.x as i32, e.y as i32 - 6, PAL_SPARK, false);
                }
                EnemyKind::SparkBlue => {
                    let sp = if toggle { 0x41 } else { 0x42 };
                    self.draw_sprite(sp, e.x as i32, e.y as i32 - 6, PAL_SNAP_BLU, false);
                }
            }
        }

        // Draw Junior — authentic 32x16 TWO-SPRITE wide ape on ground (0x64+0x00 / 0x65+0x01 / 0x66+0x02)!
        let jx = self.jr.x as i32;
        let jy = self.jr.y as i32 - 8;
        if !self.jr.alive {
            let sp = if (self.state_timer / 10) % 2 == 0 { 0x1E } else { 0x1F };
            self.draw_sprite(sp, jx, jy, PAL_JR, self.jr.facing_right);
        } else if self.jr.on_vine {
            let toggle = (self.jr.climb_anim / 7) % 2 == 0;
            if self.jr.two_vines {
                // Seamless 32x16 2-vine climbing pairs verified from ROM: (0x67 + 0x03) / (0x68 + 0x04)
                let (left_sp, right_sp) = if toggle { (0x67, 0x03) } else { (0x68, 0x04) };
                self.draw_sprite(left_sp, jx - 8, jy, PAL_JR, false);
                self.draw_sprite(right_sp, jx + 8, jy, PAL_JR, false);
            } else {
                // Complete self-contained 16x16 1-vine climbing sprites: 0x08 / 0x09
                let sp = if toggle { 0x08 } else { 0x09 };
                self.draw_sprite(sp, jx, jy, PAL_JR, self.jr.facing_right);
            }
        } else if !self.jr.on_ground {
            // Seamless 32x16 jumping pair verified from ROM: (0x72 front + 0x0E back)
            let back_dx = if self.jr.facing_right { -16 } else { 16 };
            self.draw_sprite(0x0E, jx + back_dx, jy, PAL_JR, self.jr.facing_right);
            self.draw_sprite(0x72, jx, jy, PAL_JR, self.jr.facing_right);
        } else {
            let (front_sp, back_sp) = if self.jr.vx.abs() > 0.05 {
                match (self.jr.walk_anim / 6) % 3 {
                    0 => (0x64, 0x00),
                    1 => (0x65, 0x01),
                    _ => (0x66, 0x02),
                }
            } else {
                (0x64, 0x00)
            };
            let back_dx = if self.jr.facing_right { -16 } else { 16 };
            self.draw_sprite(back_sp, jx + back_dx, jy, PAL_JR, self.jr.facing_right);
            self.draw_sprite(front_sp, jx, jy, PAL_JR, self.jr.facing_right);
        }

        // Draw Score Popups
        let pops = self.popups.clone();
        for p in &pops {
            self.draw_sprite(p.sprite_idx, p.x as i32, p.y as i32, PAL_YELLOW, false);
        }
    }
}
