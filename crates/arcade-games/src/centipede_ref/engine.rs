#![allow(dead_code, unused_imports, clippy::all)]
//! Complete native Rust clone of Atari Centipede (1980).
//!
//! Implements the 240x256 vertical arcade CRT playfield (30x32 8x8 tiles),
//! authentic decoded ROM tiles & 14-wave color palettes, 2D player bug-blaster
//! movement with analog stick + D-Pad/keyboard support, centipede segment chains
//! & splitting, poisoned-mushroom vertical dives, Flea/Spider/Scorpion AI,
//! 300/600/900 distance-based spider scoring, end-of-life mushroom restoration,
//! extra life every 12,000 points, 1P/2P alternating play, High Score entry, and Attract mode.

use crate::centipede_ref::assets::{
    char_to_tile, hw_color_to_rgb, SPRITE_CENTIPEDE_BODY, SPRITE_CENTIPEDE_HEAD,
    SPRITE_CENTIPEDE_TURN, SPRITE_EXPLOSION, SPRITE_FLEA, SPRITE_SCORPION, SPRITE_SCORE_300,
    SPRITE_SCORE_600, SPRITE_SCORE_900, SPRITE_SPIDER, TILES, TILE_BULLET,
    TILE_MUSHROOM_NORMAL, TILE_MUSHROOM_POISON, TILE_PLAYER, WAVE_PALETTES,
};
use crate::centipede_ref::audio::{CentipedeAudio, SfxKind};

pub const SCREEN_WIDTH: usize = 240;
pub const SCREEN_HEIGHT: usize = 256;
pub const TILE_COLS: usize = 30;
pub const TILE_ROWS: usize = 32;

const EXTRA_LIFE_STEP: u32 = 12_000;
const START_LIVES: u8 = 3;
const PLAYER_SPEED: f32 = 2.6;
const PLAYER_MIN_Y: f32 = 200.0; // row 25
const PLAYER_MAX_Y: f32 = 248.0; // row 31
const PLAYER_MAX_X: f32 = (SCREEN_WIDTH - 8) as f32;
const BULLET_SPEED: f32 = 8.0;

const DEFAULT_ATTRACT_SCORES: [(u32, &str); 8] = [
    (16_543, "EJD"),
    (15_432, "DFT"),
    (14_320, "CAD"),
    (13_210, "DCB"),
    (13_010, "ED "),
    (12_805, "DEW"),
    (12_201, "DFW"),
    (12_102, "GJR"),
];

/// All arcade inputs for a single 60 Hz simulation frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameInputs {
    pub move_x: f32,
    pub move_y: f32,
    pub fire: bool,
    pub p2_move_x: f32,
    pub p2_move_y: f32,
    pub p2_fire: bool,
    pub start1: bool,
    pub start2: bool,
    pub coin1: bool,
    pub coin2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Attract,
    PlayerBanner,
    Playing,
    PlayerDeath,
    RestoreMushrooms,
    HighScoreEntry,
    GameOver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MushroomCell {
    pub health: u8, // 0 = empty, 1..=4 = damaged..intact
    pub poisoned: bool,
}

#[derive(Clone, Debug)]
pub struct CentipedeSegment {
    pub x: f32,
    pub y: f32,
    pub dir_x: f32,         // +1.0 right, -1.0 left
    pub vertical_dir: f32,  // +1.0 down, -1.0 up (in player area)
    pub drop_remaining: f32,
    pub poison_diving: bool,
    pub is_head: bool,
    pub fast: bool,
}

#[derive(Clone, Debug)]
pub struct Bullet {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Spider {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub steer_timer: u16,
}

#[derive(Clone, Debug)]
pub struct Flea {
    pub x: f32,
    pub y: f32,
    pub hp: u8,
    pub last_row: usize,
}

#[derive(Clone, Debug)]
pub struct Scorpion {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
}

#[derive(Clone, Debug)]
pub struct Explosion {
    pub x: f32,
    pub y: f32,
    pub timer: u16,
    pub max_timer: u16,
}

#[derive(Clone, Debug)]
pub struct ScorePopup {
    pub x: f32,
    pub y: f32,
    pub pair: (usize, usize),
    pub timer: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighScoreEntry {
    pub score: u32,
    pub initials: [char; 3],
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub score: u32,
    pub next_extra_life: u32,
    pub lives: u8,
    pub wave: u16,
    pub mushrooms: [[MushroomCell; TILE_COLS]; TILE_ROWS],
    pub high_score_checked: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerState {
    pub fn new() -> Self {
        Self {
            score: 0,
            next_extra_life: EXTRA_LIFE_STEP,
            lives: START_LIVES,
            wave: 1,
            mushrooms: [[MushroomCell::default(); TILE_COLS]; TILE_ROWS],
            high_score_checked: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HighScorePrompt {
    pub player_idx: usize,
    pub initials: [char; 3],
    pub cursor: usize,
    pub repeat_cooldown: u8,
}

/// Complete native Centipede simulation, audio & 240x256 RGB software renderer.
pub struct CentipedeGame {
    pub mode: GameMode,
    pub free_play: bool,
    pub credits: u8,
    pub num_players: u8,
    pub current_player: usize,
    pub players: [PlayerState; 2],
    pub high_score: u32,
    pub high_scores: Vec<HighScoreEntry>,

    pub player_x: f32,
    pub player_y: f32,
    pub bullet: Option<Bullet>,
    pub segments: Vec<CentipedeSegment>,
    pub spider: Option<Spider>,
    pub flea: Option<Flea>,
    pub scorpion: Option<Scorpion>,
    pub explosions: Vec<Explosion>,
    pub popups: Vec<ScorePopup>,
    pub hs_prompt: Option<HighScorePrompt>,

    pub spider_timer: u16,
    pub flea_cooldown: u16,
    pub scorpion_timer: u16,
    pub extra_head_timer: u16,
    pub state_timer: u16,
    pub restore_cursor: usize,
    pub frame_count: u64,

    pub framebuffer: Vec<u8>,
    pub audio: CentipedeAudio,
    pub audio_samples: Vec<f32>,

    rng_state: u32,
    prev_inputs: GameInputs,
}

impl CentipedeGame {
    pub fn new(free_play: bool) -> Self {
        let mut game = Self {
            mode: GameMode::Attract,
            free_play,
            credits: 0,
            num_players: 1,
            current_player: 0,
            players: [PlayerState::new(), PlayerState::new()],
            high_score: 0,
            high_scores: Vec::new(),
            player_x: 116.0,
            player_y: 240.0,
            bullet: None,
            segments: Vec::new(),
            spider: None,
            flea: None,
            scorpion: None,
            explosions: Vec::new(),
            popups: Vec::new(),
            hs_prompt: None,
            spider_timer: 200,
            flea_cooldown: 120,
            scorpion_timer: 420,
            extra_head_timer: 360,
            state_timer: 0,
            restore_cursor: 0,
            frame_count: 0,
            framebuffer: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            audio: CentipedeAudio::new(),
            audio_samples: Vec::new(),
            rng_state: 0xCE17_1980,
            prev_inputs: GameInputs::default(),
        };
        game.populate_mushrooms(0);
        game.spawn_wave(1);
        game.render();
        game
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.num_players = 1;
        self.current_player = 0;
        self.players = [PlayerState::new(), PlayerState::new()];
        self.player_x = 116.0;
        self.player_y = 240.0;
        self.bullet = None;
        self.spider = None;
        self.flea = None;
        self.scorpion = None;
        self.explosions.clear();
        self.popups.clear();
        self.hs_prompt = None;
        self.audio.stop_all();
        self.populate_mushrooms(0);
        self.spawn_wave(1);
        self.render();
    }

    pub fn cur_player(&self) -> &PlayerState {
        &self.players[self.current_player]
    }

    pub fn cur_player_mut(&mut self) -> &mut PlayerState {
        &mut self.players[self.current_player]
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x
    }

    fn populate_mushrooms(&mut self, player_idx: usize) {
        self.players[player_idx].mushrooms = [[MushroomCell::default(); TILE_COLS]; TILE_ROWS];
        let mut placed = 0;
        let mut attempts = 0;
        while placed < 44 && attempts < 400 {
            attempts += 1;
            let row = 2 + (self.next_rand() as usize % 27); // rows 2..=28
            let col = self.next_rand() as usize % TILE_COLS;
            if self.players[player_idx].mushrooms[row][col].health == 0 {
                self.players[player_idx].mushrooms[row][col] = MushroomCell {
                    health: 4,
                    poisoned: false,
                };
                placed += 1;
            }
        }
    }

    fn spawn_wave(&mut self, wave: u16) {
        self.segments.clear();
        let cycle = (wave.saturating_sub(1)) % 12;
        let body_len = 12 - cycle as usize;
        let extra_heads = cycle as usize;

        // Connected centipede at row 2 (y = 16)
        let dir_x = if (wave % 2) == 1 { 1.0 } else { -1.0 };
        let start_x = 120.0;
        for i in 0..body_len {
            self.segments.push(CentipedeSegment {
                x: (start_x - dir_x * (i as f32 * 8.0)).clamp(0.0, (SCREEN_WIDTH - 8) as f32),
                y: 16.0,
                dir_x,
                vertical_dir: 1.0,
                drop_remaining: 0.0,
                poison_diving: false,
                is_head: i == 0,
                fast: wave >= 13,
            });
        }

        // Detached fast heads
        for h in 0..extra_heads {
            let hx = ((h * 3 + 2) % (TILE_COLS - 2) + 1) as f32 * 8.0;
            let hdir = if h % 2 == 0 { 1.0 } else { -1.0 };
            self.segments.push(CentipedeSegment {
                x: hx,
                y: 16.0,
                dir_x: hdir,
                vertical_dir: 1.0,
                drop_remaining: 0.0,
                poison_diving: false,
                is_head: true,
                fast: true,
            });
        }

        self.extra_head_timer = 480;
    }

    pub fn insert_coin(&mut self) {
        if self.credits < 99 {
            self.credits += 1;
        }
        self.audio.play_sfx(SfxKind::Coin);
    }

    pub fn start_game(&mut self, two_players: bool) -> bool {
        let needed = if two_players { 2 } else { 1 };
        if !self.free_play {
            if self.credits < needed {
                return false;
            }
            self.credits -= needed;
        }

        self.num_players = if two_players { 2 } else { 1 };
        self.current_player = 0;
        self.players = [PlayerState::new(), PlayerState::new()];
        self.populate_mushrooms(0);
        if two_players {
            self.populate_mushrooms(1);
        }
        self.player_x = 116.0;
        self.player_y = 240.0;
        self.bullet = None;
        self.spider = None;
        self.flea = None;
        self.scorpion = None;
        self.explosions.clear();
        self.popups.clear();
        self.hs_prompt = None;
        self.spider_timer = 220;
        self.flea_cooldown = 150;
        self.scorpion_timer = 450;
        self.audio.stop_all();
        self.spawn_wave(1);
        self.mode = GameMode::PlayerBanner;
        self.state_timer = 65;
        true
    }

    /// Advances simulation by one 60 Hz frame, synthesizing audio & rendering RGB pixels.
    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin_pressed =
            (inputs.coin1 && !self.prev_inputs.coin1) || (inputs.coin2 && !self.prev_inputs.coin2);
        if coin_pressed && !self.free_play {
            self.insert_coin();
        }

        let start1_pressed = inputs.start1 && !self.prev_inputs.start1;
        let start2_pressed = inputs.start2 && !self.prev_inputs.start2;

        if matches!(self.mode, GameMode::Attract | GameMode::GameOver) {
            if start2_pressed {
                self.start_game(true);
            } else if start1_pressed {
                self.start_game(false);
            }
        }

        match self.mode {
            GameMode::Attract => self.step_attract(),
            GameMode::PlayerBanner => self.step_player_banner(),
            GameMode::Playing => self.step_playing(inputs),
            GameMode::PlayerDeath => self.step_player_death(),
            GameMode::RestoreMushrooms => self.step_restore_mushrooms(),
            GameMode::HighScoreEntry => self.step_high_score_entry(inputs),
            GameMode::GameOver => self.step_game_over(),
        }

        self.audio.step_frame_audio(&mut self.audio_samples);
        self.render();
        self.prev_inputs = inputs;
    }

    fn step_attract(&mut self) {
        self.audio.set_centipede(false, 0);
        self.audio.set_spider(false);
        self.audio.set_flea(false, 0.0);
        self.audio.set_scorpion(false);

        // AI-controlled shooter blaster: actively dodges threats & shoots up at Centipede & Spider
        let mut move_x = 0.0f32;
        let mut move_y = 0.0f32;
        let mut dodging = false;

        // 1. Dodge imminent danger (Spider, Flea, or low Centipede segments)
        let px = self.player_x + 4.0;
        let py = self.player_y + 4.0;
        if let Some(sp) = &self.spider {
            let dx = px - (sp.x + 8.0);
            let dy = py - (sp.y + 4.0);
            if dx * dx + dy * dy < 32.0 * 32.0 {
                move_x = if dx >= 0.0 { 1.0 } else { -1.0 };
                move_y = if dy >= 0.0 { 1.0 } else { -1.0 };
                dodging = true;
            }
        }
        if !dodging {
            if let Some(fl) = &self.flea {
                let dx = px - (fl.x + 8.0);
                let dy = py - (fl.y + 4.0);
                if dx.abs() < 20.0 && dy.abs() < 34.0 {
                    move_x = if dx >= 0.0 { 1.0 } else { -1.0 };
                    dodging = true;
                }
            }
        }
        if !dodging {
            for seg in &self.segments {
                let dx = px - (seg.x + 4.0);
                let dy = py - (seg.y + 4.0);
                if dx * dx + dy * dy < 28.0 * 28.0 {
                    move_x = if dx >= 0.0 { 1.0 } else { -1.0 };
                    move_y = if dy >= 0.0 { 1.0 } else { -1.0 };
                    dodging = true;
                    break;
                }
            }
        }

        // 2. Track target (Spider if visible, else Flea, else lowest Centipede segment)
        let mut target_x: Option<f32> = None;
        if !dodging {
            if let Some(sp) = &self.spider {
                if sp.x > 4.0 && sp.x < (SCREEN_WIDTH - 20) as f32 {
                    target_x = Some(sp.x + 4.0);
                }
            }
            if target_x.is_none() {
                if let Some(fl) = &self.flea {
                    target_x = Some(fl.x + 4.0);
                }
            }
            if target_x.is_none() {
                if let Some(seg) = self
                    .segments
                    .iter()
                    .max_by(|a, b| a.y.total_cmp(&b.y))
                {
                    target_x = Some(seg.x);
                }
            }
            if let Some(tx) = target_x {
                let diff = tx - self.player_x;
                if diff.abs() > 3.0 {
                    move_x = diff.signum();
                }
            }
            // Gently patrol vertically within the bottom zone
            let desired_y = 232.0 + ((self.frame_count as f32 * 0.04).sin() * 10.0);
            let ydiff = desired_y - self.player_y;
            if ydiff.abs() > 2.0 {
                move_y = ydiff.signum() * 0.6;
            }
        }

        // Apply AI blaster movement with mushroom collision
        let nx = (self.player_x + move_x * (PLAYER_SPEED * 0.85)).clamp(0.0, PLAYER_MAX_X);
        if !self.box_hits_mushroom(nx, self.player_y, 7.0, 7.0) {
            self.player_x = nx;
        }
        let ny = (self.player_y + move_y * (PLAYER_SPEED * 0.75)).clamp(PLAYER_MIN_Y, PLAYER_MAX_Y);
        if !self.box_hits_mushroom(self.player_x, ny, 7.0, 7.0) {
            self.player_y = ny;
        }

        // Fire when clear and roughly aligned (or periodic burst)
        if self.bullet.is_none() {
            let aligned = target_x.is_some_and(|tx| (tx - self.player_x).abs() < 22.0);
            if aligned || (self.frame_count % 14 == 0) {
                self.bullet = Some(Bullet {
                    x: self.player_x,
                    y: self.player_y - 6.0,
                });
            }
        }

        self.step_bullet();
        self.step_centipede_segments();

        // Spider in attract mode
        if self.spider.is_none() {
            if self.spider_timer > 0 {
                self.spider_timer -= 1;
            } else {
                self.spawn_spider();
            }
        }
        self.step_spider(true);

        // Flea in attract mode when bottom mushrooms thin out
        if self.flea.is_none() {
            if self.flea_cooldown > 0 {
                self.flea_cooldown -= 1;
            } else if self.count_player_zone_mushrooms() < 5 {
                let col = self.next_rand() as usize % TILE_COLS;
                self.flea = Some(Flea {
                    x: col as f32 * 8.0,
                    y: 16.0,
                    hp: 2,
                    last_row: 2,
                });
            }
        }
        self.step_flea();

        // Scorpion occasionally in attract mode
        if self.scorpion.is_none() {
            if self.scorpion_timer > 0 {
                self.scorpion_timer -= 1;
            } else {
                self.spawn_scorpion();
            }
        }
        self.step_scorpion();

        // If AI blaster gets hit in attract, pop an explosion and respawn smoothly
        if self.check_player_death() {
            self.explosions.push(Explosion {
                x: self.player_x - 4.0,
                y: self.player_y,
                timer: 0,
                max_timer: 24,
            });
            self.player_x = 116.0;
            self.player_y = 240.0;
            self.bullet = None;
        }

        self.step_effects();

        // Respawn centipede wave if cleared during attract
        if self.segments.is_empty() {
            let next_wave = (self.cur_player().wave % 14) + 1;
            self.cur_player_mut().wave = next_wave;
            self.spawn_wave(next_wave);
            let total_mushrooms: usize = self
                .cur_player()
                .mushrooms
                .iter()
                .flat_map(|r| r.iter())
                .filter(|c| c.health > 0)
                .count();
            if total_mushrooms < 22 {
                self.populate_mushrooms(0);
            }
        }
    }

    fn step_player_banner(&mut self) {
        self.audio.set_centipede(false, 0);
        self.audio.set_spider(false);
        self.audio.set_flea(false, 0.0);
        self.audio.set_scorpion(false);

        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.state_timer == 0 {
            self.mode = GameMode::Playing;
        }
    }

    fn active_controls(&self, inputs: GameInputs) -> (f32, f32, bool, bool) {
        if self.num_players == 2 && self.current_player == 1 {
            let mx = if inputs.p2_move_x.abs() > 0.05 {
                inputs.p2_move_x
            } else {
                inputs.move_x
            };
            let my = if inputs.p2_move_y.abs() > 0.05 {
                inputs.p2_move_y
            } else {
                inputs.move_y
            };
            let fire = inputs.p2_fire || inputs.fire;
            let prev_fire = self.prev_inputs.p2_fire || self.prev_inputs.fire;
            (mx, my, fire, fire && !prev_fire)
        } else {
            (
                inputs.move_x,
                inputs.move_y,
                inputs.fire,
                inputs.fire && !self.prev_inputs.fire,
            )
        }
    }

    fn step_playing(&mut self, inputs: GameInputs) {
        let (mx, my, fire_held, _) = self.active_controls(inputs);

        // 1. Player movement clamped to player area with smooth mushroom collision
        let dx = mx.clamp(-1.0, 1.0) * PLAYER_SPEED;
        let dy = my.clamp(-1.0, 1.0) * PLAYER_SPEED;
        let nx = (self.player_x + dx).clamp(0.0, PLAYER_MAX_X);
        if !self.box_hits_mushroom(nx, self.player_y, 7.0, 7.0) {
            self.player_x = nx;
        }
        let ny = (self.player_y + dy).clamp(PLAYER_MIN_Y, PLAYER_MAX_Y);
        if !self.box_hits_mushroom(self.player_x, ny, 7.0, 7.0) {
            self.player_y = ny;
        }

        // 2. Firing (1 active shot at a time; auto-fires immediately when clear)
        if fire_held && self.bullet.is_none() {
            self.bullet = Some(Bullet {
                x: self.player_x,
                y: self.player_y - 6.0,
            });
            self.audio.play_sfx(SfxKind::Fire);
        }

        // 3. Move bullet & resolve collisions
        self.step_bullet();

        // 4. Move centipede segments
        self.step_centipede_segments();

        // Extra solo head pressure if segments linger in player zone
        let any_in_player_zone = self.segments.iter().any(|s| s.y >= PLAYER_MIN_Y);
        if any_in_player_zone {
            if self.extra_head_timer > 0 {
                self.extra_head_timer -= 1;
            } else {
                self.extra_head_timer = 320;
                let from_left = (self.next_rand() & 1) == 0;
                self.segments.push(CentipedeSegment {
                    x: if from_left { 0.0 } else { (SCREEN_WIDTH - 8) as f32 },
                    y: 208.0,
                    dir_x: if from_left { 1.0 } else { -1.0 },
                    vertical_dir: 1.0,
                    drop_remaining: 0.0,
                    poison_diving: false,
                    is_head: true,
                    fast: true,
                });
            }
        }

        // 5. Flea spawning & stepping
        if self.flea.is_none() {
            if self.flea_cooldown > 0 {
                self.flea_cooldown -= 1;
            } else if self.count_player_zone_mushrooms() < 5 {
                let col = self.next_rand() as usize % TILE_COLS;
                self.flea = Some(Flea {
                    x: col as f32 * 8.0,
                    y: 16.0,
                    hp: 2,
                    last_row: 2,
                });
            }
        }
        self.step_flea();

        // 6. Spider spawning & stepping
        if self.spider.is_none() {
            if self.spider_timer > 0 {
                self.spider_timer -= 1;
            } else {
                self.spawn_spider();
            }
        }
        self.step_spider(true);

        // 7. Scorpion spawning & stepping
        if self.scorpion.is_none() {
            if self.scorpion_timer > 0 {
                self.scorpion_timer -= 1;
            } else if self.cur_player().wave >= 1 {
                self.spawn_scorpion();
            }
        }
        self.step_scorpion();

        // 8. Check player collision with centipede / spider / flea
        if self.check_player_death() {
            self.trigger_player_death();
            return;
        }

        // 9. Explosions & popups
        self.step_effects();

        // 10. Audio voice states
        self.audio
            .set_centipede(!self.segments.is_empty(), self.segments.len());
        self.audio.set_spider(self.spider.is_some());
        if let Some(f) = &self.flea {
            self.audio.set_flea(true, (f.y - 16.0) / 240.0);
        } else {
            self.audio.set_flea(false, 0.0);
        }
        self.audio.set_scorpion(self.scorpion.is_some());

        // 11. Wave clear
        if self.segments.is_empty() {
            let next_wave = self.cur_player().wave.saturating_add(1);
            self.cur_player_mut().wave = next_wave;
            self.spawn_wave(next_wave);
            self.spider = None;
            self.flea = None;
            self.scorpion = None;
            self.spider_timer = 180;
            self.scorpion_timer = 360;
        }
    }

    fn box_hits_mushroom(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let c0 = ((x + 1.0) / 8.0).floor().max(0.0) as usize;
        let c1 = ((x + w - 1.0) / 8.0).floor().min((TILE_COLS - 1) as f32) as usize;
        let r0 = ((y + 1.0) / 8.0).floor().max(0.0) as usize;
        let r1 = ((y + h - 1.0) / 8.0).floor().min((TILE_ROWS - 1) as f32) as usize;
        let grid = &self.cur_player().mushrooms;
        for row in r0..=r1 {
            for col in c0..=c1 {
                if grid[row][col].health > 0 {
                    return true;
                }
            }
        }
        false
    }

    fn count_player_zone_mushrooms(&self) -> usize {
        let grid = &self.cur_player().mushrooms;
        let mut count = 0;
        for row in 25..TILE_ROWS {
            for col in 0..TILE_COLS {
                if grid[row][col].health > 0 {
                    count += 1;
                }
            }
        }
        count
    }

    fn step_bullet(&mut self) {
        let Some(mut b) = self.bullet.take() else {
            return;
        };
        let is_playing = self.mode == GameMode::Playing;

        // Step in sub-steps of 4px so fast bullets never tunnel through 8px mushrooms or segments
        for _ in 0..2 {
            b.y -= BULLET_SPEED * 0.5;
            if b.y < 14.0 {
                return;
            }

            let bx = b.x + 3.5;
            let by = b.y + 2.0;

            // Check centipede segments
            if let Some(hit_idx) = self.segments.iter().position(|s| {
                (bx - (s.x + 4.0)).abs() < 6.5 && (by - (s.y + 4.0)).abs() < 5.5
            }) {
                let seg = self.segments.remove(hit_idx);
                if is_playing {
                    let pts = if seg.is_head { 100 } else { 10 };
                    self.award_points(self.current_player, pts);
                    self.audio.play_sfx(SfxKind::HitSegment);
                }
                self.explosions.push(Explosion {
                    x: seg.x - 4.0,
                    y: seg.y,
                    timer: 0,
                    max_timer: 15,
                });

                // Place mushroom at snapped cell
                let col = ((seg.x + 4.0) / 8.0).floor().clamp(0.0, (TILE_COLS - 1) as f32) as usize;
                let row = ((seg.y + 4.0) / 8.0).floor().clamp(2.0, (TILE_ROWS - 2) as f32) as usize;
                self.cur_player_mut().mushrooms[row][col] = MushroomCell {
                    health: 4,
                    poisoned: false,
                };

                // Split: trailing segment becomes a new head
                if hit_idx < self.segments.len() {
                    self.segments[hit_idx].is_head = true;
                }
                return;
            }

            // Check spider
            if let Some(sp) = &self.spider {
                if (bx - (sp.x + 8.0)).abs() < 9.0 && (by - (sp.y + 4.0)).abs() < 6.0 {
                    let sp = self.spider.take().unwrap();
                    let dy = (sp.y - self.player_y).abs();
                    let (pts, pair) = if dy <= 24.0 {
                        (900, SPRITE_SCORE_900)
                    } else if dy <= 52.0 {
                        (600, SPRITE_SCORE_600)
                    } else {
                        (300, SPRITE_SCORE_300)
                    };
                    if is_playing {
                        self.award_points(self.current_player, pts);
                        self.audio.play_sfx(SfxKind::ExplosionEnemy);
                    }
                    self.popups.push(ScorePopup {
                        x: sp.x,
                        y: sp.y,
                        pair,
                        timer: 45,
                    });
                    self.spider_timer = 240;
                    return;
                }
            }

            // Check flea
            if let Some(fl) = &mut self.flea {
                if (bx - (fl.x + 8.0)).abs() < 8.5 && (by - (fl.y + 4.0)).abs() < 6.0 {
                    fl.hp = fl.hp.saturating_sub(1);
                    if fl.hp == 0 {
                        let fl = self.flea.take().unwrap();
                        if is_playing {
                            self.award_points(self.current_player, 200);
                            self.audio.play_sfx(SfxKind::ExplosionEnemy);
                        }
                        self.explosions.push(Explosion {
                            x: fl.x,
                            y: fl.y,
                            timer: 0,
                            max_timer: 18,
                        });
                        self.flea_cooldown = 180;
                    } else if is_playing {
                        self.audio.play_sfx(SfxKind::HitSegment);
                    }
                    return;
                }
            }

            // Check scorpion
            if let Some(sc) = &self.scorpion {
                if (bx - (sc.x + 8.0)).abs() < 9.0 && (by - (sc.y + 4.0)).abs() < 6.0 {
                    let sc = self.scorpion.take().unwrap();
                    if is_playing {
                        self.award_points(self.current_player, 1000);
                        self.audio.play_sfx(SfxKind::ExplosionEnemy);
                    }
                    self.explosions.push(Explosion {
                        x: sc.x,
                        y: sc.y,
                        timer: 0,
                        max_timer: 18,
                    });
                    self.scorpion_timer = 480;
                    return;
                }
            }

            // Check mushrooms
            let col = (bx / 8.0).floor().clamp(0.0, (TILE_COLS - 1) as f32) as usize;
            let row = (by / 8.0).floor().clamp(0.0, (TILE_ROWS - 1) as f32) as usize;
            if row >= 2 && self.cur_player().mushrooms[row][col].health > 0 {
                let cell = &mut self.cur_player_mut().mushrooms[row][col];
                cell.health -= 1;
                if cell.health == 0 {
                    cell.poisoned = false;
                }
                if is_playing {
                    self.award_points(self.current_player, 1);
                    self.audio.play_sfx(SfxKind::HitMushroom);
                }
                return;
            }
        }

        self.bullet = Some(b);
    }

    fn step_centipede_segments(&mut self) {
        let wave = self.cur_player().wave;
        let base_speed = (1.65 + (wave.min(10) as f32 - 1.0) * 0.06).min(2.3);
        let grid = self.cur_player().mushrooms;

        for seg in &mut self.segments {
            let speed = if seg.fast {
                (base_speed * 1.25).min(2.6)
            } else {
                base_speed
            };

            if seg.poison_diving {
                seg.y += speed * 1.2;
                if seg.y >= PLAYER_MAX_Y {
                    seg.y = PLAYER_MAX_Y;
                    seg.poison_diving = false;
                    seg.vertical_dir = -1.0;
                    seg.drop_remaining = 0.0;
                }
                continue;
            }

            if seg.drop_remaining > 0.0 {
                let step = speed.min(seg.drop_remaining);
                seg.y += seg.vertical_dir * step;
                seg.drop_remaining -= step;
                if seg.drop_remaining <= 0.001 {
                    seg.drop_remaining = 0.0;
                    seg.y = (seg.y / 8.0).round() * 8.0;
                    if seg.y >= PLAYER_MAX_Y {
                        seg.y = PLAYER_MAX_Y;
                        seg.vertical_dir = -1.0;
                    } else if seg.vertical_dir < 0.0 && seg.y <= PLAYER_MIN_Y {
                        seg.y = PLAYER_MIN_Y;
                        seg.vertical_dir = 1.0;
                    }
                }
                continue;
            }

            let next_x = seg.x + seg.dir_x * speed;
            let hit_wall = next_x < 0.0 || next_x > (SCREEN_WIDTH - 8) as f32;

            let row = ((seg.y + 4.0) / 8.0).floor().clamp(0.0, (TILE_ROWS - 1) as f32) as usize;
            let probe_x = if seg.dir_x > 0.0 { next_x + 7.5 } else { next_x + 0.5 };
            let col = (probe_x / 8.0).floor().clamp(0.0, (TILE_COLS - 1) as f32) as usize;
            let cell = grid[row][col];
            let hit_mushroom = cell.health > 0;

            if hit_wall || hit_mushroom {
                seg.x = seg.x.clamp(0.0, (SCREEN_WIDTH - 8) as f32);
                seg.x = (seg.x / 8.0).round() * 8.0;
                seg.dir_x = -seg.dir_x;
                if hit_mushroom && cell.poisoned {
                    seg.poison_diving = true;
                } else {
                    seg.drop_remaining = 8.0;
                }
            } else {
                seg.x = next_x;
            }
        }
    }

    fn spawn_spider(&mut self) {
        let from_left = (self.next_rand() & 1) == 0;
        let vx = if from_left { 1.45 } else { -1.45 };
        let vy = if (self.next_rand() & 1) == 0 { 1.6 } else { -1.6 };
        let y = 184.0 + (self.next_rand() % 48) as f32;
        self.spider = Some(Spider {
            x: if from_left { -12.0 } else { SCREEN_WIDTH as f32 - 4.0 },
            y,
            vx,
            vy,
            steer_timer: 28,
        });
    }

    fn step_spider(&mut self, eat_mushrooms: bool) {
        let Some(mut sp) = self.spider.take() else {
            return;
        };
        sp.x += sp.vx;
        sp.y += sp.vy;
        if sp.y <= 176.0 {
            sp.y = 176.0;
            sp.vy = sp.vy.abs();
        } else if sp.y >= PLAYER_MAX_Y {
            sp.y = PLAYER_MAX_Y;
            sp.vy = -sp.vy.abs();
        }
        if sp.steer_timer > 0 {
            sp.steer_timer -= 1;
        } else {
            sp.steer_timer = 18 + (self.next_rand() % 28) as u16;
            sp.vy = match self.next_rand() % 3 {
                0 => -1.7,
                1 => 1.7,
                _ => 0.0,
            };
            if (self.next_rand() % 4) == 0 {
                sp.vx = if sp.vx >= 0.0 { 1.45 } else { -1.45 };
            }
        }

        if eat_mushrooms {
            let c0 = ((sp.x + 2.0) / 8.0).floor().clamp(0.0, (TILE_COLS - 1) as f32) as usize;
            let c1 = ((sp.x + 13.0) / 8.0).floor().clamp(0.0, (TILE_COLS - 1) as f32) as usize;
            let row = ((sp.y + 4.0) / 8.0).floor().clamp(2.0, (TILE_ROWS - 1) as f32) as usize;
            for col in c0..=c1 {
                if self.cur_player().mushrooms[row][col].health > 0 && (self.next_rand() % 3) == 0 {
                    self.cur_player_mut().mushrooms[row][col] = MushroomCell::default();
                }
            }
        }

        if sp.x >= -18.0 && sp.x <= SCREEN_WIDTH as f32 + 18.0 {
            self.spider = Some(sp);
        } else {
            self.spider_timer = 200 + (self.next_rand() % 140) as u16;
        }
    }

    fn step_flea(&mut self) {
        let Some(mut fl) = self.flea.take() else {
            return;
        };
        let speed = if fl.hp == 1 { 3.5 } else { 2.1 };
        fl.y += speed;
        let row = ((fl.y + 4.0) / 8.0).floor().clamp(2.0, (TILE_ROWS - 1) as f32) as usize;
        if row != fl.last_row && row < TILE_ROWS - 1 {
            fl.last_row = row;
            let col = ((fl.x + 4.0) / 8.0).floor().clamp(0.0, (TILE_COLS - 1) as f32) as usize;
            if self.cur_player().mushrooms[row][col].health == 0 && (self.next_rand() % 4) == 0 {
                self.cur_player_mut().mushrooms[row][col] = MushroomCell {
                    health: 4,
                    poisoned: false,
                };
            }
        }
        if fl.y < SCREEN_HEIGHT as f32 {
            self.flea = Some(fl);
        } else {
            self.flea_cooldown = 120;
        }
    }

    fn spawn_scorpion(&mut self) {
        let from_left = (self.next_rand() & 1) == 0;
        let row = 4 + (self.next_rand() as usize % 15);
        self.scorpion = Some(Scorpion {
            x: if from_left { -16.0 } else { SCREEN_WIDTH as f32 + 4.0 },
            y: row as f32 * 8.0,
            vx: if from_left { 1.65 } else { -1.65 },
        });
    }

    fn step_scorpion(&mut self) {
        let Some(mut sc) = self.scorpion.take() else {
            return;
        };
        sc.x += sc.vx;
        let col = ((sc.x + 8.0) / 8.0).floor().clamp(0.0, (TILE_COLS - 1) as f32) as usize;
        let row = ((sc.y + 4.0) / 8.0).floor().clamp(2.0, (TILE_ROWS - 1) as f32) as usize;
        if self.cur_player().mushrooms[row][col].health > 0 {
            self.cur_player_mut().mushrooms[row][col].poisoned = true;
        }
        if sc.x >= -20.0 && sc.x <= SCREEN_WIDTH as f32 + 20.0 {
            self.scorpion = Some(sc);
        } else {
            self.scorpion_timer = 420 + (self.next_rand() % 240) as u16;
        }
    }

    fn check_player_death(&self) -> bool {
        let px = self.player_x + 4.0;
        let py = self.player_y + 4.0;
        for seg in &self.segments {
            if (px - (seg.x + 4.0)).abs() < 6.5 && (py - (seg.y + 4.0)).abs() < 6.5 {
                return true;
            }
        }
        if let Some(sp) = &self.spider {
            if (px - (sp.x + 8.0)).abs() < 9.0 && (py - (sp.y + 4.0)).abs() < 6.5 {
                return true;
            }
        }
        if let Some(fl) = &self.flea {
            if (px - (fl.x + 8.0)).abs() < 8.0 && (py - (fl.y + 4.0)).abs() < 6.5 {
                return true;
            }
        }
        false
    }

    fn trigger_player_death(&mut self) {
        self.cur_player_mut().lives = self.cur_player().lives.saturating_sub(1);
        self.bullet = None;
        self.audio.set_centipede(false, 0);
        self.audio.set_spider(false);
        self.audio.set_flea(false, 0.0);
        self.audio.set_scorpion(false);
        self.audio.play_sfx(SfxKind::ExplosionPlayer);
        self.explosions.push(Explosion {
            x: self.player_x - 4.0,
            y: self.player_y,
            timer: 0,
            max_timer: 45,
        });
        self.mode = GameMode::PlayerDeath;
        self.state_timer = 65;
    }

    fn step_player_death(&mut self) {
        self.step_effects();
        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.state_timer == 0 {
            self.spider = None;
            self.flea = None;
            self.scorpion = None;
            self.restore_cursor = 0;
            self.mode = GameMode::RestoreMushrooms;
        }
    }

    fn step_restore_mushrooms(&mut self) {
        // Restore damaged or poisoned mushrooms one-by-one (+5 pts each)
        let idx_limit = TILE_ROWS * TILE_COLS;
        while self.restore_cursor < idx_limit {
            let row = self.restore_cursor / TILE_COLS;
            let col = self.restore_cursor % TILE_COLS;
            self.restore_cursor += 1;
            let cell = self.cur_player().mushrooms[row][col];
            if cell.health > 0 && (cell.health < 4 || cell.poisoned) {
                self.cur_player_mut().mushrooms[row][col] = MushroomCell {
                    health: 4,
                    poisoned: false,
                };
                self.award_points(self.current_player, 5);
                self.audio.play_sfx(SfxKind::MushroomRestore);
                return;
            }
        }

        // Finished restoring mushrooms
        if self.cur_player().lives == 0 {
            self.advance_after_player_out();
            return;
        }

        if self.num_players == 2 {
            let other = 1 - self.current_player;
            if self.players[other].lives > 0 {
                self.current_player = other;
            }
        }
        let wave = self.cur_player().wave;
        self.spawn_wave(wave);
        self.player_x = 116.0;
        self.player_y = 240.0;
        self.mode = GameMode::PlayerBanner;
        self.state_timer = 60;
    }

    fn advance_after_player_out(&mut self) {
        if self.num_players == 2 {
            let other = 1 - self.current_player;
            if self.players[other].lives > 0 {
                self.current_player = other;
                let wave = self.cur_player().wave;
                self.spawn_wave(wave);
                self.player_x = 116.0;
                self.player_y = 240.0;
                self.mode = GameMode::PlayerBanner;
                self.state_timer = 60;
                return;
            }
        }

        for idx in 0..self.num_players as usize {
            if !self.players[idx].high_score_checked {
                self.players[idx].high_score_checked = true;
                let sc = self.players[idx].score;
                if self.qualifies_for_high_score(sc) {
                    self.current_player = idx;
                    self.hs_prompt = Some(HighScorePrompt {
                        player_idx: idx,
                        initials: ['A', 'A', 'A'],
                        cursor: 0,
                        repeat_cooldown: 0,
                    });
                    self.mode = GameMode::HighScoreEntry;
                    return;
                }
            }
        }

        self.mode = GameMode::GameOver;
        self.state_timer = 150;
    }

    fn step_high_score_entry(&mut self, inputs: GameInputs) {
        self.audio.set_centipede(false, 0);
        self.audio.set_spider(false);
        self.audio.set_flea(false, 0.0);
        self.audio.set_scorpion(false);

        let (mx, _, _, fire_edge) = self.active_controls(inputs);
        let confirm = fire_edge || (inputs.start1 && !self.prev_inputs.start1);
        let move_left = mx < -0.35;
        let move_right = mx > 0.35;

        let Some(mut prompt) = self.hs_prompt.take() else {
            self.mode = GameMode::GameOver;
            self.state_timer = 150;
            return;
        };

        if prompt.repeat_cooldown > 0 {
            prompt.repeat_cooldown -= 1;
        }
        if (move_left || move_right) && prompt.repeat_cooldown == 0 {
            prompt.initials[prompt.cursor] =
                step_initial_char(prompt.initials[prompt.cursor], move_right);
            prompt.repeat_cooldown = 8;
        } else if !move_left && !move_right {
            prompt.repeat_cooldown = 0;
        }

        if confirm {
            if prompt.cursor < 2 {
                prompt.cursor += 1;
                self.audio.play_sfx(SfxKind::Coin);
                self.hs_prompt = Some(prompt);
            } else {
                let sc = self.players[prompt.player_idx].score;
                self.record_high_score(sc, prompt.initials);
                self.audio.play_sfx(SfxKind::ExtraLife);
                self.advance_after_player_out();
            }
        } else {
            self.hs_prompt = Some(prompt);
        }
    }

    fn step_game_over(&mut self) {
        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.state_timer == 0 {
            self.mode = GameMode::Attract;
            self.populate_mushrooms(0);
            self.spawn_wave(1);
        }
    }

    fn step_effects(&mut self) {
        for e in &mut self.explosions {
            e.timer += 1;
        }
        self.explosions.retain(|e| e.timer < e.max_timer);

        for p in &mut self.popups {
            p.timer = p.timer.saturating_sub(1);
        }
        self.popups.retain(|p| p.timer > 0);
    }

    fn award_points(&mut self, player_idx: usize, pts: u32) {
        let p = &mut self.players[player_idx];
        p.score = (p.score + pts).min(999_999);
        while p.score >= p.next_extra_life {
            p.lives = p.lives.saturating_add(1);
            p.next_extra_life += EXTRA_LIFE_STEP;
            self.audio.play_sfx(SfxKind::ExtraLife);
        }
        if p.score > self.high_score {
            self.high_score = p.score;
        }
    }

    pub fn qualifies_for_high_score(&self, score: u32) -> bool {
        if score == 0 {
            return false;
        }
        if self.high_scores.len() < 8 {
            return true;
        }
        self.high_scores.last().is_some_and(|e| score > e.score)
    }

    pub fn record_high_score(&mut self, score: u32, initials: [char; 3]) {
        if score == 0 {
            return;
        }
        self.high_scores.push(HighScoreEntry { score, initials });
        self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
        self.high_scores.truncate(8);
        if let Some(top) = self.high_scores.first() {
            if top.score > self.high_score {
                self.high_score = top.score;
            }
        }
    }

    // -------------------------------------------------------------------------
    // Software 240x256 RGB Renderer
    // -------------------------------------------------------------------------

    fn active_palettes(&self) -> ([[u8; 3]; 4], [[u8; 3]; 4]) {
        let wave_idx = (self.cur_player().wave.saturating_sub(1) as usize) % WAVE_PALETTES.len();
        let [c1, c2, c3] = WAVE_PALETTES[wave_idx];
        let r1 = hw_color_to_rgb(c1);
        let r2 = hw_color_to_rgb(c2);
        let r3 = hw_color_to_rgb(c3);
        let pf_pal = [[0, 0, 0], r1, r3, r2];
        let spr_pal = [[0, 0, 0], r2, r3, r1];
        (pf_pal, spr_pal)
    }

    pub fn render(&mut self) {
        self.framebuffer.fill(0);
        for px in self.framebuffer.chunks_exact_mut(4) {
            px[3] = 255;
        }

        let (pf_pal, spr_pal) = self.active_palettes();

        // 1. Mushrooms
        let mushrooms = self.cur_player().mushrooms;
        for (row, r_cells) in mushrooms.iter().enumerate().skip(2) {
            for (col, cell) in r_cells.iter().enumerate() {
                if cell.health > 0 {
                    let state_idx = (cell.health as usize).saturating_sub(1).min(3);
                    let tile_idx = if cell.poisoned {
                        TILE_MUSHROOM_POISON[state_idx]
                    } else {
                        TILE_MUSHROOM_NORMAL[state_idx]
                    };
                    self.blit_tile(col * 8, row * 8, tile_idx, &pf_pal, false);
                }
            }
        }

        // 2. HUD (top 2 rows)
        let p1_str = format!("{:>6}", self.players[0].score);
        self.draw_text_tiles(0, 0, &p1_str, &pf_pal);
        let p1_lives = self.players[0].lives.saturating_sub(1).min(6);
        for i in 0..p1_lives {
            self.blit_tile((1 + i as usize) * 8, 8, TILE_PLAYER, &pf_pal, false);
        }

        let display_hi = if self.mode == GameMode::Attract {
            self.high_score.max(DEFAULT_ATTRACT_SCORES[0].0)
        } else {
            self.high_score
        };
        let hi_str = format!("{:>6}", display_hi);
        self.draw_text_tiles(12, 0, &hi_str, &pf_pal);

        if self.num_players == 2 || self.players[1].score > 0 {
            let p2_str = format!("{:>6}", self.players[1].score);
            self.draw_text_tiles(24, 0, &p2_str, &pf_pal);
            let p2_lives = self.players[1].lives.saturating_sub(1).min(6);
            for i in 0..p2_lives {
                self.blit_tile((28 - i as usize) * 8, 8, TILE_PLAYER, &pf_pal, false);
            }
        }

        // 3. Centipede segments
        let anim = ((self.frame_count / 3) % 4) as usize;
        let segs = self.segments.clone();
        for seg in &segs {
            let flip_x = seg.dir_x > 0.0;
            let pair = if seg.drop_remaining > 0.0 || seg.poison_diving {
                SPRITE_CENTIPEDE_TURN[anim % SPRITE_CENTIPEDE_TURN.len()]
            } else if seg.is_head {
                SPRITE_CENTIPEDE_HEAD[anim]
            } else {
                SPRITE_CENTIPEDE_BODY[anim]
            };
            self.blit_sprite_pair(seg.x.round() as i32 - 4, seg.y.round() as i32, pair, &spr_pal, flip_x);
        }

        // 4. Spider, Flea, Scorpion
        if let Some(sp) = self.spider.clone() {
            let sp_anim = ((self.frame_count / 4) % 3) as usize;
            self.blit_sprite_pair(
                sp.x.round() as i32,
                sp.y.round() as i32,
                SPRITE_SPIDER[sp_anim],
                &spr_pal,
                false,
            );
        }
        if let Some(fl) = self.flea.clone() {
            let fl_anim = ((self.frame_count / 4) % 2) as usize;
            self.blit_sprite_pair(
                fl.x.round() as i32 - 4,
                fl.y.round() as i32,
                SPRITE_FLEA[fl_anim],
                &spr_pal,
                false,
            );
        }
        if let Some(sc) = self.scorpion.clone() {
            let sc_anim = ((self.frame_count / 4) % 2) as usize;
            self.blit_sprite_pair(
                sc.x.round() as i32,
                sc.y.round() as i32,
                SPRITE_SCORPION[sc_anim],
                &spr_pal,
                sc.vx > 0.0,
            );
        }

        // 5. Player & Bullet
        if matches!(
            self.mode,
            GameMode::Attract
                | GameMode::Playing
                | GameMode::PlayerBanner
                | GameMode::RestoreMushrooms
        ) {
            self.blit_tile(
                self.player_x.round() as usize,
                self.player_y.round() as usize,
                TILE_PLAYER,
                &pf_pal,
                false,
            );
        }
        if let Some(b) = &self.bullet {
            self.blit_tile_clipped(
                b.x.round() as i32,
                b.y.round() as i32,
                TILE_BULLET,
                &pf_pal,
                false,
            );
        }

        // 6. Explosions & Popups
        let exps = self.explosions.clone();
        for e in &exps {
            let idx = ((e.timer as usize * SPRITE_EXPLOSION.len()) / e.max_timer.max(1) as usize)
                .min(SPRITE_EXPLOSION.len() - 1);
            self.blit_sprite_pair(
                e.x.round() as i32,
                e.y.round() as i32,
                SPRITE_EXPLOSION[idx],
                &spr_pal,
                false,
            );
        }
        let pops = self.popups.clone();
        for p in &pops {
            // Centipede ROM spider score tiles (300/600/900) are stored horizontally mirrored.
            self.blit_sprite_pair(p.x.round() as i32, p.y.round() as i32, p.pair, &spr_pal, true);
        }

        // 7. Overlays for Attract, Banners, High Score Entry, Game Over
        match self.mode {
            GameMode::Attract => {
                self.draw_text_centered(2, "CENTIPEDE", &spr_pal);
                self.draw_text_centered(4, "HIGH SCORES", &pf_pal);
                if self.high_scores.is_empty() {
                    for (i, (sc, ini)) in DEFAULT_ATTRACT_SCORES.iter().enumerate() {
                        let line = format!("{:>6} {}", sc, ini);
                        self.draw_text_centered(5 + i, &line, &pf_pal);
                    }
                } else {
                    let entries = self.high_scores.clone();
                    for (i, e) in entries.iter().enumerate() {
                        let initials: String = e.initials.iter().collect();
                        let line = format!("{:>6} {}", e.score, initials);
                        self.draw_text_centered(5 + i, &line, &pf_pal);
                    }
                }
                let coin_str = if self.free_play {
                    "FREE PLAY"
                } else {
                    "1 COIN 1 PLAY"
                };
                self.draw_text_centered(14, coin_str, &pf_pal);
                self.draw_text_centered(16, "BONUS EVERY 12000", &pf_pal);
                if (self.frame_count / 24) % 2 == 0 {
                    self.draw_text_centered(18, "PUSH START", &spr_pal);
                }
            }
            GameMode::PlayerBanner => {
                let msg = format!("PLAYER {}", self.current_player + 1);
                self.draw_text_centered(14, &msg, &pf_pal);
            }
            GameMode::HighScoreEntry => {
                if let Some(prompt) = self.hs_prompt.clone() {
                    let pstr = format!("PLAYER {}", prompt.player_idx + 1);
                    self.draw_text_centered(8, &pstr, &pf_pal);
                    self.draw_text_centered(11, "GREAT SCORE", &pf_pal);
                    self.draw_text_centered(13, "ENTER YOUR INITIALS", &pf_pal);
                    let mut chars = prompt.initials;
                    if (self.frame_count / 10) % 2 == 1 {
                        chars[prompt.cursor] = '-';
                    }
                    let init_str: String = chars.iter().collect();
                    self.draw_text_centered(17, &init_str, &pf_pal);
                }
            }
            GameMode::GameOver => {
                if self.num_players == 2 {
                    let pstr = format!("PLAYER {}", self.current_player + 1);
                    self.draw_text_centered(13, &pstr, &pf_pal);
                }
                self.draw_text_centered(15, "GAME OVER", &pf_pal);
            }
            _ => {}
        }
    }

    fn draw_text_tiles(&mut self, start_col: usize, row: usize, text: &str, pal: &[[u8; 3]; 4]) {
        for (i, ch) in text.chars().enumerate() {
            let col = start_col + i;
            if col >= TILE_COLS || row >= TILE_ROWS {
                break;
            }
            let tile = char_to_tile(ch);
            if tile != 0x40 {
                self.blit_tile(col * 8, row * 8, tile, pal, false);
            }
        }
    }

    fn draw_text_centered(&mut self, row: usize, text: &str, pal: &[[u8; 3]; 4]) {
        let len = text.chars().count();
        let col = TILE_COLS.saturating_sub(len) / 2;
        self.draw_text_tiles(col, row, text, pal);
    }

    fn blit_tile(&mut self, x: usize, y: usize, tile_idx: usize, pal: &[[u8; 3]; 4], flip_x: bool) {
        self.blit_tile_clipped(x as i32, y as i32, tile_idx, pal, flip_x);
    }

    fn blit_tile_clipped(
        &mut self,
        x: i32,
        y: i32,
        tile_idx: usize,
        pal: &[[u8; 3]; 4],
        flip_x: bool,
    ) {
        let tile = &TILES[tile_idx & 0xFF];
        for tr in 0..8 {
            let py = y + tr as i32;
            if py < 0 || py >= SCREEN_HEIGHT as i32 {
                continue;
            }
            for tc in 0..8 {
                let src_c = if flip_x { 7 - tc } else { tc };
                let px_val = tile[tr * 8 + src_c];
                if px_val == 0 {
                    continue;
                }
                let px = x + tc as i32;
                if px < 0 || px >= SCREEN_WIDTH as i32 {
                    continue;
                }
                let rgb = pal[px_val as usize];
                let off = (py as usize * SCREEN_WIDTH + px as usize) * 4;
                self.framebuffer[off] = rgb[0];
                self.framebuffer[off + 1] = rgb[1];
                self.framebuffer[off + 2] = rgb[2];
                self.framebuffer[off + 3] = 255;
            }
        }
    }

    fn blit_sprite_pair(
        &mut self,
        x: i32,
        y: i32,
        pair: (usize, usize),
        pal: &[[u8; 3]; 4],
        flip_x: bool,
    ) {
        if flip_x {
            self.blit_tile_clipped(x, y, pair.1, pal, true);
            self.blit_tile_clipped(x + 8, y, pair.0, pal, true);
        } else {
            self.blit_tile_clipped(x, y, pair.0, pal, false);
            self.blit_tile_clipped(x + 8, y, pair.1, pal, false);
        }
    }
}

fn step_initial_char(cur: char, forward: bool) -> char {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ ";
    let pos = ALPHABET
        .iter()
        .position(|&b| b as char == cur)
        .unwrap_or(0);
    let next = if forward {
        (pos + 1) % ALPHABET.len()
    } else {
        (pos + ALPHABET.len() - 1) % ALPHABET.len()
    };
    ALPHABET[next] as char
}
