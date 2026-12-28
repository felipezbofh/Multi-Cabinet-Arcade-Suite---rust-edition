#![allow(dead_code, unused_imports, clippy::all)]
//! Complete native Rust clone of Atari Asteroids (1979).
//!
//! Implements the 1024x768 DVG vector coordinate space, authentic decoded ROM
//! geometry & vector font, Quadrascan phosphor CRT software renderer, ship inertia/drag,
//! hyperspace risk, 4-shape asteroid splitting, wave progression, Large/Small flying
//! saucers with score-scaled aim, extra lives every 10,000 points, 1P/2P alternating
//! play, Top-10 High Score entry, and Attract mode.

use crate::asteroids_ref::assets::{
    glyph_for_char, ASTEROID_SHAPES, FONT_CHAR_ADVANCE, SAUCER_SEGS, SHIP_SEGS,
    SHRAPNEL_FRAMES, STR_1_COIN_1_PLAY, STR_ENTER_INITIALS, STR_FREE_PLAY,
    STR_GAME_OVER, STR_HIGH_SCORES, STR_ONE_OF_TEN_BEST, STR_PLAYER, STR_PUSH_HYPERSPACE,
    STR_PUSH_ROTATE, THRUST_SEGS, VecSeg,
};
use crate::asteroids_ref::audio::{AsteroidsAudio, ExplosionSize, SaucerSound, SfxKind};

pub const SCREEN_WIDTH: usize = 1024;
pub const SCREEN_HEIGHT: usize = 768;

const EXTRA_LIFE_STEP: u32 = 10_000;
const START_LIVES: u8 = 3;
const MAX_PLAYER_BULLETS: usize = 4;
const MAX_SAUCER_BULLETS: usize = 2;
const BULLET_LIFETIME: u16 = 58;
const SAUCER_BULLET_LIFETIME: u16 = 58;
const SHIP_ROT_SPEED: f32 = 0.072; // rad/frame (~4.12 deg/frame)
const SHIP_THRUST_ACCEL: f32 = 0.135;
const SHIP_MAX_SPEED: f32 = 8.2;
const SHIP_DRAG: f32 = 0.989;
const SHIP_RADIUS: f32 = 10.5;
const SHIP_SCALE: f32 = 0.28;

/// All arcade inputs for a single 60 Hz simulation frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub rotate_left: bool,
    pub rotate_right: bool,
    pub thrust: bool,
    pub fire: bool,
    pub hyperspace: bool,
    pub p2_rotate_left: bool,
    pub p2_rotate_right: bool,
    pub p2_thrust: bool,
    pub p2_fire: bool,
    pub p2_hyperspace: bool,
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
    HighScoreEntry,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsteroidSize {
    Large,
    Medium,
    Small,
}

impl AsteroidSize {
    pub fn scale(self) -> f32 {
        match self {
            Self::Large => 1.25,
            Self::Medium => 0.625,
            Self::Small => 0.3125,
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Self::Large => 35.0,
            Self::Medium => 17.5,
            Self::Small => 9.0,
        }
    }

    pub fn points(self) -> u32 {
        match self {
            Self::Large => 20,
            Self::Medium => 50,
            Self::Small => 100,
        }
    }

    pub fn explosion_size(self) -> ExplosionSize {
        match self {
            Self::Large => ExplosionSize::Large,
            Self::Medium => ExplosionSize::Medium,
            Self::Small => ExplosionSize::Small,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaucerKind {
    Large,
    Small,
}

impl SaucerKind {
    pub fn scale(self) -> f32 {
        match self {
            Self::Large => 0.60,
            Self::Small => 0.32,
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Self::Large => 18.0,
            Self::Small => 10.0,
        }
    }

    pub fn points(self) -> u32 {
        match self {
            Self::Large => 200,
            Self::Small => 1000,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Asteroid {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: AsteroidSize,
    pub shape_idx: usize,
}

#[derive(Clone, Debug)]
pub struct Bullet {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ttl: u16,
    pub from_saucer: bool,
}

#[derive(Clone, Debug)]
pub struct Saucer {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub kind: SaucerKind,
    pub fire_timer: u16,
    pub steer_timer: u16,
}

#[derive(Clone, Debug)]
pub struct Ship {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub angle: f32, // 0 = UP, +PI/2 = RIGHT
    pub thrusting: bool,
    pub hyperspace_timer: u16,
}

impl Default for Ship {
    fn default() -> Self {
        Self {
            x: SCREEN_WIDTH as f32 * 0.5,
            y: SCREEN_HEIGHT as f32 * 0.5,
            vx: 0.0,
            vy: 0.0,
            angle: 0.0,
            thrusting: false,
            hyperspace_timer: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExplosionEffect {
    pub x: f32,
    pub y: f32,
    pub frame: u16,
    pub max_frames: u16,
}

#[derive(Clone, Debug)]
pub struct ShipDebrisSeg {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub angle: f32,
    pub spin: f32,
    pub length: f32,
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
    pub asteroids: Vec<Asteroid>,
    pub saucer_timer: u16,
    pub wave_clear_timer: u16,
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
            asteroids: Vec::new(),
            saucer_timer: 660,
            wave_clear_timer: 0,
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

/// Complete native Asteroids game state, simulation, audio & CRT vector framebuffer.
pub struct AsteroidsGame {
    pub mode: GameMode,
    pub free_play: bool,
    pub crt_phosphor: bool,
    pub credits: u8,
    pub num_players: u8,
    pub current_player: usize,
    pub players: [PlayerState; 2],
    pub high_score: u32,
    pub high_scores: Vec<HighScoreEntry>,
    pub ship: Ship,
    pub bullets: Vec<Bullet>,
    pub saucer: Option<Saucer>,
    pub explosions: Vec<ExplosionEffect>,
    pub ship_debris: Vec<ShipDebrisSeg>,
    pub attract_asteroids: Vec<Asteroid>,
    pub attract_saucer: Option<Saucer>,
    pub attract_saucer_timer: u16,
    pub attract_ship: Ship,
    pub attract_ship_respawn: u16,
    pub attract_fire_cd: u16,
    pub attract_bullets: Vec<Bullet>,
    pub attract_explosions: Vec<ExplosionEffect>,
    pub hs_prompt: Option<HighScorePrompt>,

    pub frame_count: u64,
    pub state_timer: u16,
    pub thump_timer: u16,
    pub thump_interval: u16,
    pub thump_high: bool,
    pub wave_elapsed: u16,

    pub framebuffer: Vec<u8>,
    phosphor: Vec<u8>,
    pub gpu: crate::gpu_shared::GpuAccelerator,
    pub audio: AsteroidsAudio,
    pub audio_samples: Vec<f32>,

    rng_state: u32,
    prev_inputs: GameInputs,
}

impl AsteroidsGame {
    pub fn new(free_play: bool) -> Self {
        let mut game = Self {
            mode: GameMode::Attract,
            free_play,
            crt_phosphor: true,
            credits: 0,
            num_players: 1,
            current_player: 0,
            players: [PlayerState::new(), PlayerState::new()],
            high_score: 0,
            high_scores: Vec::new(),
            ship: Ship::default(),
            bullets: Vec::new(),
            saucer: None,
            explosions: Vec::new(),
            ship_debris: Vec::new(),
            attract_asteroids: Vec::new(),
            attract_saucer: None,
            attract_saucer_timer: 180,
            attract_ship: Ship::default(),
            attract_ship_respawn: 0,
            attract_fire_cd: 20,
            attract_bullets: Vec::new(),
            attract_explosions: Vec::new(),
            hs_prompt: None,
            frame_count: 0,
            state_timer: 0,
            thump_timer: 40,
            thump_interval: 54,
            thump_high: false,
            wave_elapsed: 0,
            framebuffer: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            phosphor: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT],
            gpu: crate::gpu_shared::GpuAccelerator::new(),
            audio: AsteroidsAudio::new(),
            audio_samples: Vec::new(),
            rng_state: 0xA57E_201D,
            prev_inputs: GameInputs::default(),
        };
        game.spawn_attract_field();
        game.render();
        game
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.num_players = 1;
        self.current_player = 0;
        self.players = [PlayerState::new(), PlayerState::new()];
        self.ship = Ship::default();
        self.bullets.clear();
        self.saucer = None;
        self.explosions.clear();
        self.ship_debris.clear();
        self.hs_prompt = None;
        self.state_timer = 0;
        self.audio.stop_all();
        self.phosphor.fill(0);
        self.spawn_attract_field();
        self.render();
    }

    pub fn cur_player(&self) -> &PlayerState {
        &self.players[self.current_player]
    }

    pub fn cur_player_mut(&mut self) -> &mut PlayerState {
        &mut self.players[self.current_player]
    }

    fn next_rand(&mut self) -> u32 {
        // 32-bit xorshift
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x
    }

    fn rand_f32(&mut self) -> f32 {
        (self.next_rand() & 0x00FF_FFFF) as f32 / 16_777_216.0
    }

    fn rand_range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.rand_f32()
    }

    fn spawn_attract_field(&mut self) {
        self.attract_asteroids.clear();
        for _ in 0..8 {
            let x = self.rand_range(0.0, SCREEN_WIDTH as f32);
            let y = self.rand_range(0.0, SCREEN_HEIGHT as f32);
            let ang = self.rand_range(0.0, std::f32::consts::TAU);
            let spd = self.rand_range(0.8, 2.0);
            let shape_idx = (self.next_rand() as usize) % 4;
            let size = match (self.next_rand() % 3) as u8 {
                0 => AsteroidSize::Large,
                1 => AsteroidSize::Medium,
                _ => AsteroidSize::Small,
            };
            self.attract_asteroids.push(Asteroid {
                x,
                y,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                size,
                shape_idx,
            });
        }
        self.attract_saucer = None;
        self.attract_saucer_timer = 150;
        self.attract_ship = Ship::default();
        self.attract_ship_respawn = 0;
        self.attract_fire_cd = 18;
        self.attract_bullets.clear();
        self.attract_explosions.clear();
    }

    pub fn wave_asteroid_count(wave: u16) -> usize {
        (4 + (wave.saturating_sub(1) as usize) * 2).min(11)
    }

    fn spawn_wave_asteroids(&mut self, player_idx: usize) {
        let wave = self.players[player_idx].wave;
        let count = Self::wave_asteroid_count(wave);
        let mut list = Vec::with_capacity(count);
        for i in 0..count {
            let (x, y) = if i % 2 == 0 {
                let x = if self.rand_f32() < 0.5 {
                    self.rand_range(10.0, 170.0)
                } else {
                    self.rand_range(SCREEN_WIDTH as f32 - 170.0, SCREEN_WIDTH as f32 - 10.0)
                };
                let y = self.rand_range(0.0, SCREEN_HEIGHT as f32);
                (x, y)
            } else {
                let x = self.rand_range(0.0, SCREEN_WIDTH as f32);
                let y = if self.rand_f32() < 0.5 {
                    self.rand_range(10.0, 140.0)
                } else {
                    self.rand_range(SCREEN_HEIGHT as f32 - 140.0, SCREEN_HEIGHT as f32 - 10.0)
                };
                (x, y)
            };
            let ang = self.rand_range(0.0, std::f32::consts::TAU);
            let spd = self.rand_range(0.95, 2.15) + (wave.min(6) as f32 - 1.0) * 0.08;
            let shape_idx = (self.next_rand() as usize) % 4;
            list.push(Asteroid {
                x,
                y,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                size: AsteroidSize::Large,
                shape_idx,
            });
        }
        self.players[player_idx].asteroids = list;
        self.players[player_idx].saucer_timer = 660;
        self.players[player_idx].wave_clear_timer = 0;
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
        self.spawn_wave_asteroids(0);
        if two_players {
            self.spawn_wave_asteroids(1);
        }
        self.ship = Ship::default();
        self.bullets.clear();
        self.saucer = None;
        self.explosions.clear();
        self.ship_debris.clear();
        self.hs_prompt = None;
        self.thump_interval = 54;
        self.thump_timer = 30;
        self.thump_high = false;
        self.wave_elapsed = 0;
        self.audio.stop_all();
        self.mode = GameMode::PlayerBanner;
        self.state_timer = 75;
        true
    }

    /// Advances the entire game by one 60 Hz frame, updates `framebuffer` and `audio_samples`.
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
            GameMode::HighScoreEntry => self.step_high_score_entry(inputs),
            GameMode::GameOver => self.step_game_over(),
        }

        self.audio.step_frame_audio(&mut self.audio_samples);
        self.render();
        self.prev_inputs = inputs;
    }

    fn step_attract(&mut self) {
        self.audio.set_thrust(false);
        self.audio.set_saucer(SaucerSound::Off);

        // Move drifting attract asteroids
        for a in &mut self.attract_asteroids {
            a.x = wrap_x(a.x + a.vx);
            a.y = wrap_y(a.y + a.vy);
        }

        // Keep asteroid field lively in attract mode
        if self.attract_asteroids.len() < 4 {
            let from_horiz = (self.next_rand() & 1) == 0;
            let (x, y) = if from_horiz {
                (
                    if (self.next_rand() & 2) == 0 { 12.0 } else { SCREEN_WIDTH as f32 - 12.0 },
                    self.rand_range(40.0, SCREEN_HEIGHT as f32 - 40.0),
                )
            } else {
                (
                    self.rand_range(40.0, SCREEN_WIDTH as f32 - 40.0),
                    if (self.next_rand() & 2) == 0 { 12.0 } else { SCREEN_HEIGHT as f32 - 12.0 },
                )
            };
            let ang = self.rand_range(0.0, std::f32::consts::TAU);
            let spd = self.rand_range(0.9, 1.9);
            let shape_idx = (self.next_rand() as usize) % 4;
            self.attract_asteroids.push(Asteroid {
                x,
                y,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                size: AsteroidSize::Large,
                shape_idx,
            });
        }

        // AI demo ship pilot: aims at nearest saucer/asteroid, thrusts, dodges & fires
        if self.attract_ship_respawn > 0 {
            self.attract_ship_respawn -= 1;
            self.attract_ship.thrusting = false;
            if self.attract_ship_respawn == 0 {
                self.attract_ship = Ship::default();
            }
        } else {
            let mut target_pos: Option<(f32, f32, f32)> = None;
            if let Some(s) = &self.attract_saucer {
                let d2 = toroidal_dist_sq(self.attract_ship.x, self.attract_ship.y, s.x, s.y);
                target_pos = Some((s.x, s.y, d2));
            }
            for a in &self.attract_asteroids {
                let d2 = toroidal_dist_sq(self.attract_ship.x, self.attract_ship.y, a.x, a.y);
                if target_pos.map_or(true, |(_, _, best)| d2 < best) {
                    target_pos = Some((a.x, a.y, d2));
                }
            }

            let mut want_thrust = false;
            let mut aligned = false;
            if let Some((tx, ty, d2)) = target_pos {
                let (dx, dy) = toroidal_delta(self.attract_ship.x, self.attract_ship.y, tx, ty);
                // Ship angle 0 = UP (0, -1), +PI/2 = RIGHT (1, 0)
                let desired = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU);
                let mut diff = desired - self.attract_ship.angle;
                while diff > std::f32::consts::PI {
                    diff -= std::f32::consts::TAU;
                }
                while diff < -std::f32::consts::PI {
                    diff += std::f32::consts::TAU;
                }
                if diff > 0.06 {
                    self.attract_ship.angle += SHIP_ROT_SPEED * 0.85;
                } else if diff < -0.06 {
                    self.attract_ship.angle -= SHIP_ROT_SPEED * 0.85;
                }
                self.attract_ship.angle = self.attract_ship.angle.rem_euclid(std::f32::consts::TAU);
                aligned = diff.abs() < 0.18;

                // Thrust periodically or when far from targets, and burst away if very close
                let spd_sq =
                    self.attract_ship.vx * self.attract_ship.vx + self.attract_ship.vy * self.attract_ship.vy;
                want_thrust = (d2 > 220.0 * 220.0 && spd_sq < 6.0 && (self.frame_count / 24) % 3 == 0)
                    || (d2 < 110.0 * 110.0 && diff.abs() > 1.2);
            }

            let dir_x = self.attract_ship.angle.sin();
            let dir_y = -self.attract_ship.angle.cos();
            self.attract_ship.thrusting = want_thrust;
            if want_thrust {
                self.attract_ship.vx += dir_x * SHIP_THRUST_ACCEL * 0.85;
                self.attract_ship.vy += dir_y * SHIP_THRUST_ACCEL * 0.85;
                let spd = (self.attract_ship.vx * self.attract_ship.vx
                    + self.attract_ship.vy * self.attract_ship.vy)
                    .sqrt();
                if spd > SHIP_MAX_SPEED * 0.65 {
                    let s = (SHIP_MAX_SPEED * 0.65) / spd;
                    self.attract_ship.vx *= s;
                    self.attract_ship.vy *= s;
                }
            }
            self.attract_ship.vx *= SHIP_DRAG;
            self.attract_ship.vy *= SHIP_DRAG;
            self.attract_ship.x = wrap_x(self.attract_ship.x + self.attract_ship.vx);
            self.attract_ship.y = wrap_y(self.attract_ship.y + self.attract_ship.vy);

            if self.attract_fire_cd > 0 {
                self.attract_fire_cd -= 1;
            }
            let ai_bullets = self.attract_bullets.iter().filter(|b| !b.from_saucer).count();
            if aligned && self.attract_fire_cd == 0 && ai_bullets < MAX_PLAYER_BULLETS {
                self.attract_bullets.push(Bullet {
                    x: wrap_x(self.attract_ship.x + dir_x * 15.0),
                    y: wrap_y(self.attract_ship.y + dir_y * 15.0),
                    vx: self.attract_ship.vx * 0.35 + dir_x * 10.2,
                    vy: self.attract_ship.vy * 0.35 + dir_y * 10.2,
                    ttl: BULLET_LIFETIME,
                    from_saucer: false,
                });
                self.attract_fire_cd = 16;
            }
        }

        // Attract saucer spawning, steering, and firing
        if self.attract_saucer_timer > 0 {
            self.attract_saucer_timer -= 1;
        }
        if self.attract_saucer.is_none() && self.attract_saucer_timer == 0 {
            let from_left = (self.next_rand() & 1) == 0;
            let kind = if (self.next_rand() % 3) == 0 {
                SaucerKind::Small
            } else {
                SaucerKind::Large
            };
            let spd = if kind == SaucerKind::Small { 2.8 } else { 2.1 };
            self.attract_saucer = Some(Saucer {
                x: if from_left { 0.0 } else { SCREEN_WIDTH as f32 },
                y: self.rand_range(80.0, SCREEN_HEIGHT as f32 - 80.0),
                vx: if from_left { spd } else { -spd },
                vy: 0.0,
                kind,
                fire_timer: 42,
                steer_timer: 70,
            });
        }
        if let Some(mut s) = self.attract_saucer.take() {
            s.x += s.vx;
            s.y = wrap_y(s.y + s.vy);
            if s.steer_timer > 0 {
                s.steer_timer -= 1;
            } else {
                s.steer_timer = 65;
                let dir = match self.next_rand() % 3 {
                    0 => -1.3,
                    1 => 0.0,
                    _ => 1.3,
                };
                s.vy = dir;
            }
            if s.fire_timer > 0 {
                s.fire_timer -= 1;
            } else {
                let saucer_bullets = self.attract_bullets.iter().filter(|b| b.from_saucer).count();
                if saucer_bullets < MAX_SAUCER_BULLETS {
                    let fire_angle = if s.kind == SaucerKind::Small && self.attract_ship_respawn == 0 {
                        let (dx, dy) = toroidal_delta(s.x, s.y, self.attract_ship.x, self.attract_ship.y);
                        dy.atan2(dx) + self.rand_range(-0.22, 0.22)
                    } else {
                        self.rand_range(0.0, std::f32::consts::TAU)
                    };
                    self.attract_bullets.push(Bullet {
                        x: wrap_x(s.x + fire_angle.cos() * (s.kind.radius() + 4.0)),
                        y: wrap_y(s.y + fire_angle.sin() * (s.kind.radius() + 4.0)),
                        vx: fire_angle.cos() * 7.2,
                        vy: fire_angle.sin() * 7.2,
                        ttl: SAUCER_BULLET_LIFETIME,
                        from_saucer: true,
                    });
                }
                s.fire_timer = 48;
            }
            if s.x >= -40.0 && s.x <= SCREEN_WIDTH as f32 + 40.0 {
                self.attract_saucer = Some(s);
            } else {
                self.attract_saucer_timer = 260;
            }
        }

        // Advance attract bullets
        for b in &mut self.attract_bullets {
            b.x = wrap_x(b.x + b.vx);
            b.y = wrap_y(b.y + b.vy);
            b.ttl = b.ttl.saturating_sub(1);
        }
        self.attract_bullets.retain(|b| b.ttl > 0);

        // Collisions in attract demo (silent, pure visual demo)
        let mut bullet_used = vec![false; self.attract_bullets.len()];
        let mut hit_rocks: Vec<usize> = Vec::new();
        let mut hit_saucer = false;
        let mut hit_ship = false;

        for (bi, b) in self.attract_bullets.iter().enumerate() {
            if bullet_used[bi] {
                continue;
            }
            for (ai, a) in self.attract_asteroids.iter().enumerate() {
                if hit_rocks.contains(&ai) {
                    continue;
                }
                let r = a.size.radius() + 2.5;
                if toroidal_dist_sq(b.x, b.y, a.x, a.y) <= r * r {
                    bullet_used[bi] = true;
                    hit_rocks.push(ai);
                    break;
                }
            }
            if bullet_used[bi] {
                continue;
            }
            if !b.from_saucer {
                if let Some(s) = &self.attract_saucer {
                    let r = s.kind.radius() + 2.5;
                    if toroidal_dist_sq(b.x, b.y, s.x, s.y) <= r * r {
                        bullet_used[bi] = true;
                        hit_saucer = true;
                    }
                }
            } else if self.attract_ship_respawn == 0 {
                let r = SHIP_RADIUS + 2.5;
                if toroidal_dist_sq(b.x, b.y, self.attract_ship.x, self.attract_ship.y) <= r * r {
                    bullet_used[bi] = true;
                    hit_ship = true;
                }
            }
        }

        if self.attract_ship_respawn == 0 && !hit_ship {
            for (ai, a) in self.attract_asteroids.iter().enumerate() {
                if hit_rocks.contains(&ai) {
                    continue;
                }
                let r = a.size.radius() + SHIP_RADIUS;
                if toroidal_dist_sq(self.attract_ship.x, self.attract_ship.y, a.x, a.y) <= r * r {
                    hit_rocks.push(ai);
                    hit_ship = true;
                    break;
                }
            }
        }

        let mut bi = 0;
        self.attract_bullets.retain(|_| {
            let keep = !bullet_used[bi];
            bi += 1;
            keep
        });

        hit_rocks.sort_unstable_by(|a, b| b.cmp(a));
        for ai in hit_rocks {
            let a = self.attract_asteroids.swap_remove(ai);
            self.attract_explosions.push(ExplosionEffect {
                x: a.x,
                y: a.y,
                frame: 0,
                max_frames: 24,
            });
            let child_size = match a.size {
                AsteroidSize::Large => Some(AsteroidSize::Medium),
                AsteroidSize::Medium => Some(AsteroidSize::Small),
                AsteroidSize::Small => None,
            };
            if let Some(csize) = child_size {
                for _ in 0..2 {
                    let ang = self.rand_range(0.0, std::f32::consts::TAU);
                    let spd = match csize {
                        AsteroidSize::Medium => self.rand_range(1.4, 2.6),
                        AsteroidSize::Small => self.rand_range(1.8, 3.4),
                        AsteroidSize::Large => 1.5,
                    };
                    let shape_idx = (self.next_rand() as usize) % 4;
                    self.attract_asteroids.push(Asteroid {
                        x: a.x,
                        y: a.y,
                        vx: ang.cos() * spd + a.vx * 0.25,
                        vy: ang.sin() * spd + a.vy * 0.25,
                        size: csize,
                        shape_idx,
                    });
                }
            }
        }

        if hit_saucer {
            if let Some(s) = self.attract_saucer.take() {
                self.attract_explosions.push(ExplosionEffect {
                    x: s.x,
                    y: s.y,
                    frame: 0,
                    max_frames: 28,
                });
                self.attract_saucer_timer = 260;
            }
        }

        if hit_ship {
            self.attract_explosions.push(ExplosionEffect {
                x: self.attract_ship.x,
                y: self.attract_ship.y,
                frame: 0,
                max_frames: 30,
            });
            self.attract_ship_respawn = 90;
        }

        for e in &mut self.attract_explosions {
            e.frame += 1;
        }
        self.attract_explosions.retain(|e| e.frame < e.max_frames);
    }

    fn step_player_banner(&mut self) {
        self.audio.set_thrust(false);
        self.audio.set_saucer(SaucerSound::Off);
        // Keep asteroids gently drifting during banner
        for a in &mut self.players[self.current_player].asteroids {
            a.x = wrap_x(a.x + a.vx);
            a.y = wrap_y(a.y + a.vy);
        }
        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.state_timer == 0 {
            self.mode = GameMode::Playing;
        }
    }

    fn active_controls(&self, inputs: GameInputs) -> (bool, bool, bool, bool, bool, bool, bool) {
        let p2 = self.num_players == 2 && self.current_player == 1;
        if p2 {
            let rl = inputs.p2_rotate_left || inputs.rotate_left;
            let rr = inputs.p2_rotate_right || inputs.rotate_right;
            let th = inputs.p2_thrust || inputs.thrust;
            let fi = inputs.p2_fire || inputs.fire;
            let hy = inputs.p2_hyperspace || inputs.hyperspace;
            let prev_fi = self.prev_inputs.p2_fire || self.prev_inputs.fire;
            let prev_hy = self.prev_inputs.p2_hyperspace || self.prev_inputs.hyperspace;
            (rl, rr, th, fi && !prev_fi, hy && !prev_hy, fi, hy)
        } else {
            (
                inputs.rotate_left,
                inputs.rotate_right,
                inputs.thrust,
                inputs.fire && !self.prev_inputs.fire,
                inputs.hyperspace && !self.prev_inputs.hyperspace,
                inputs.fire,
                inputs.hyperspace,
            )
        }
    }

    fn step_playing(&mut self, inputs: GameInputs) {
        let (rot_l, rot_r, thrust, fire_edge, hyper_edge, _, _) = self.active_controls(inputs);

        // 1. Update ship (or hyperspace re-entry)
        if self.ship.hyperspace_timer > 0 {
            self.audio.set_thrust(false);
            self.ship.thrusting = false;
            self.ship.hyperspace_timer -= 1;
            if self.ship.hyperspace_timer == 0 {
                self.ship.x = self.rand_range(56.0, SCREEN_WIDTH as f32 - 56.0);
                self.ship.y = self.rand_range(56.0, SCREEN_HEIGHT as f32 - 56.0);
                self.ship.vx = 0.0;
                self.ship.vy = 0.0;
                // Authentic Atari hyperspace malfunction risk (~1/6 chance scaled slightly with rocks)
                let rocks = self.cur_player().asteroids.len() as u32;
                let threshold = (rocks.min(6) + 3).min(10);
                if (self.next_rand() & 0x3F) < threshold {
                    self.kill_player_ship();
                    return;
                }
            }
        } else {
            if rot_l {
                self.ship.angle -= SHIP_ROT_SPEED;
            }
            if rot_r {
                self.ship.angle += SHIP_ROT_SPEED;
            }
            self.ship.angle = self.ship.angle.rem_euclid(std::f32::consts::TAU);

            let dir_x = self.ship.angle.sin();
            let dir_y = -self.ship.angle.cos();

            self.ship.thrusting = thrust;
            self.audio.set_thrust(thrust);
            if thrust {
                self.ship.vx += dir_x * SHIP_THRUST_ACCEL;
                self.ship.vy += dir_y * SHIP_THRUST_ACCEL;
                let spd = (self.ship.vx * self.ship.vx + self.ship.vy * self.ship.vy).sqrt();
                if spd > SHIP_MAX_SPEED {
                    let s = SHIP_MAX_SPEED / spd;
                    self.ship.vx *= s;
                    self.ship.vy *= s;
                }
            }
            self.ship.vx *= SHIP_DRAG;
            self.ship.vy *= SHIP_DRAG;
            self.ship.x = wrap_x(self.ship.x + self.ship.vx);
            self.ship.y = wrap_y(self.ship.y + self.ship.vy);

            if fire_edge {
                let player_bullets = self.bullets.iter().filter(|b| !b.from_saucer).count();
                if player_bullets < MAX_PLAYER_BULLETS {
                    self.bullets.push(Bullet {
                        x: wrap_x(self.ship.x + dir_x * 15.0),
                        y: wrap_y(self.ship.y + dir_y * 15.0),
                        vx: self.ship.vx * 0.35 + dir_x * 10.6,
                        vy: self.ship.vy * 0.35 + dir_y * 10.6,
                        ttl: BULLET_LIFETIME,
                        from_saucer: false,
                    });
                    self.audio.play_sfx(SfxKind::Fire);
                }
            }

            if hyper_edge {
                self.ship.hyperspace_timer = 22;
                self.ship.thrusting = false;
                self.audio.set_thrust(false);
                self.audio.play_sfx(SfxKind::Hyperspace);
            }
        }

        // 2. Step shared world entities (asteroids, bullets, saucer, explosions)
        self.step_world_entities(true);

        // 3. Thump heartbeat tempo (accelerates with wave elapsed time and fewer asteroids)
        if !self.cur_player().asteroids.is_empty() || self.saucer.is_some() {
            self.wave_elapsed = self.wave_elapsed.saturating_add(1);
            let rock_count = self.cur_player().asteroids.len() as i32;
            let time_reduction = (self.wave_elapsed / 90) as i32 * 3;
            let count_bonus = (12 - rock_count.min(12)) * 2;
            self.thump_interval = (54 - time_reduction - count_bonus).clamp(12, 54) as u16;
            if self.thump_timer > 0 {
                self.thump_timer -= 1;
            }
            if self.thump_timer == 0 {
                self.thump_high = !self.thump_high;
                self.audio.trigger_thump(self.thump_high);
                self.thump_timer = self.thump_interval;
            }
        }

        // 4. Wave clear progression
        if self.cur_player().asteroids.is_empty() && self.saucer.is_none() {
            let p = self.cur_player_mut();
            if p.wave_clear_timer == 0 {
                p.wave_clear_timer = 90;
            } else {
                p.wave_clear_timer -= 1;
                if p.wave_clear_timer == 0 {
                    p.wave = p.wave.saturating_add(1);
                    let idx = self.current_player;
                    self.spawn_wave_asteroids(idx);
                    self.wave_elapsed = 0;
                    self.thump_interval = 54;
                }
            }
        }
    }

    fn step_player_death(&mut self) {
        self.audio.set_thrust(false);
        for d in &mut self.ship_debris {
            d.x = wrap_x(d.x + d.vx);
            d.y = wrap_y(d.y + d.vy);
            d.angle += d.spin;
        }

        self.step_world_entities(false);

        if self.state_timer > 0 {
            self.state_timer -= 1;
        }

        // Wait until death delay completes AND spawn center is safe (or max extra wait expires)
        if self.state_timer == 0 {
            if self.cur_player().lives == 0 {
                self.ship_debris.clear();
                self.bullets.clear();
                self.saucer = None;
                self.audio.set_saucer(SaucerSound::Off);
                self.advance_after_game_over_player();
                return;
            }

            if self.is_center_safe() || self.wave_elapsed > 9999 {
                self.ship_debris.clear();
                self.ship = Ship::default();
                self.mode = GameMode::Playing;
                if self.num_players == 2 {
                    let other = 1 - self.current_player;
                    if self.players[other].lives > 0 {
                        self.current_player = other;
                        self.bullets.clear();
                        self.saucer = None;
                        self.audio.set_saucer(SaucerSound::Off);
                        self.mode = GameMode::PlayerBanner;
                        self.state_timer = 75;
                    }
                }
            }
        }
    }

    fn advance_after_game_over_player(&mut self) {
        // If 2P mode and the other player still has lives, switch to them!
        if self.num_players == 2 {
            let other = 1 - self.current_player;
            if self.players[other].lives > 0 {
                self.current_player = other;
                self.ship = Ship::default();
                self.mode = GameMode::PlayerBanner;
                self.state_timer = 75;
                return;
            }
        }

        // Check if any player qualified for Top-10 High Score entry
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
        self.state_timer = 180;
    }

    fn step_high_score_entry(&mut self, inputs: GameInputs) {
        self.audio.set_thrust(false);
        self.audio.set_saucer(SaucerSound::Off);

        let (rot_l, rot_r, _, fire_edge, hyper_edge, _, _) = self.active_controls(inputs);
        let confirm = hyper_edge || fire_edge || (inputs.start1 && !self.prev_inputs.start1);

        let Some(mut prompt) = self.hs_prompt.take() else {
            self.mode = GameMode::GameOver;
            self.state_timer = 180;
            return;
        };

        if prompt.repeat_cooldown > 0 {
            prompt.repeat_cooldown -= 1;
        }
        if (rot_l || rot_r) && prompt.repeat_cooldown == 0 {
            let cur = prompt.initials[prompt.cursor];
            prompt.initials[prompt.cursor] = step_initial_char(cur, rot_r);
            prompt.repeat_cooldown = 8;
        } else if !rot_l && !rot_r {
            prompt.repeat_cooldown = 0;
        }

        if confirm {
            if prompt.cursor < 2 {
                prompt.cursor += 1;
                self.audio.play_sfx(SfxKind::Coin);
                self.hs_prompt = Some(prompt);
            } else {
                let score = self.players[prompt.player_idx].score;
                self.record_high_score(score, prompt.initials);
                self.audio.play_sfx(SfxKind::ExtraLife);
                self.advance_after_game_over_player();
            }
        } else {
            self.hs_prompt = Some(prompt);
        }
    }

    fn step_game_over(&mut self) {
        self.audio.set_thrust(false);
        self.audio.set_saucer(SaucerSound::Off);
        for a in &mut self.players[self.current_player].asteroids {
            a.x = wrap_x(a.x + a.vx);
            a.y = wrap_y(a.y + a.vy);
        }
        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.state_timer == 0 {
            self.mode = GameMode::Attract;
            self.spawn_attract_field();
        }
    }

    fn is_center_safe(&self) -> bool {
        let cx = SCREEN_WIDTH as f32 * 0.5;
        let cy = SCREEN_HEIGHT as f32 * 0.5;
        for a in &self.cur_player().asteroids {
            if toroidal_dist_sq(a.x, a.y, cx, cy) < 115.0 * 115.0 {
                return false;
            }
        }
        if let Some(s) = &self.saucer {
            if toroidal_dist_sq(s.x, s.y, cx, cy) < 140.0 * 140.0 {
                return false;
            }
        }
        for b in &self.bullets {
            if b.from_saucer && toroidal_dist_sq(b.x, b.y, cx, cy) < 110.0 * 110.0 {
                return false;
            }
        }
        true
    }

    fn step_world_entities(&mut self, ship_alive: bool) {
        let player_idx = self.current_player;

        // Move asteroids
        for a in &mut self.players[player_idx].asteroids {
            a.x = wrap_x(a.x + a.vx);
            a.y = wrap_y(a.y + a.vy);
        }

        // Move bullets
        for b in &mut self.bullets {
            b.x = wrap_x(b.x + b.vx);
            b.y = wrap_y(b.y + b.vy);
            b.ttl = b.ttl.saturating_sub(1);
        }
        self.bullets.retain(|b| b.ttl > 0);

        // Saucer spawning & movement
        if self.saucer.is_none() && !self.players[player_idx].asteroids.is_empty() {
            if self.players[player_idx].saucer_timer > 0 {
                self.players[player_idx].saucer_timer -= 1;
            }
            if self.players[player_idx].saucer_timer == 0 {
                self.spawn_saucer(player_idx);
            }
        }

        if let Some(mut s) = self.saucer.take() {
            s.x += s.vx;
            s.y = wrap_y(s.y + s.vy);
            if s.steer_timer > 0 {
                s.steer_timer -= 1;
            } else {
                s.steer_timer = 55 + (self.next_rand() % 45) as u16;
                let vy = match self.next_rand() % 3 {
                    0 => -1.5,
                    1 => 0.0,
                    _ => 1.5,
                };
                s.vy = vy;
            }

            if s.fire_timer > 0 {
                s.fire_timer -= 1;
            } else if ship_alive {
                let saucer_bullets = self.bullets.iter().filter(|b| b.from_saucer).count();
                if saucer_bullets < MAX_SAUCER_BULLETS {
                    let fire_angle = match s.kind {
                        SaucerKind::Large => self.rand_range(0.0, std::f32::consts::TAU),
                        SaucerKind::Small => {
                            let (dx, dy) = toroidal_delta(s.x, s.y, self.ship.x, self.ship.y);
                            let base = dy.atan2(dx);
                            let sc = self.players[player_idx].score.min(40_000) as f32 / 40_000.0;
                            let spread = 0.28 * (1.0 - sc) + 0.04;
                            base + self.rand_range(-spread, spread)
                        }
                    };
                    self.bullets.push(Bullet {
                        x: wrap_x(s.x + fire_angle.cos() * (s.kind.radius() + 4.0)),
                        y: wrap_y(s.y + fire_angle.sin() * (s.kind.radius() + 4.0)),
                        vx: fire_angle.cos() * 7.5,
                        vy: fire_angle.sin() * 7.5,
                        ttl: SAUCER_BULLET_LIFETIME,
                        from_saucer: true,
                    });
                    self.audio.play_sfx(SfxKind::SaucerFire);
                }
                s.fire_timer = if s.kind == SaucerKind::Small { 38 } else { 52 };
            }

            if s.x >= -36.0 && s.x <= SCREEN_WIDTH as f32 + 36.0 {
                self.audio.set_saucer(match s.kind {
                    SaucerKind::Large => SaucerSound::Large,
                    SaucerKind::Small => SaucerSound::Small,
                });
                self.saucer = Some(s);
            } else {
                self.audio.set_saucer(SaucerSound::Off);
                let rocks = self.players[player_idx].asteroids.len();
                self.players[player_idx].saucer_timer = if rocks <= 4 { 380 } else { 640 };
            }
        } else {
            self.audio.set_saucer(SaucerSound::Off);
        }

        // Collisions: bullets vs asteroids & saucer
        let mut bullet_consumed = vec![false; self.bullets.len()];
        let mut hit_asteroid_indices: Vec<(usize, bool)> = Vec::new();
        let mut hit_saucer_by_player = false;

        for (bi, b) in self.bullets.iter().enumerate() {
            if bullet_consumed[bi] {
                continue;
            }
            for (ai, a) in self.players[player_idx].asteroids.iter().enumerate() {
                if hit_asteroid_indices.iter().any(|&(idx, _)| idx == ai) {
                    continue;
                }
                let r = a.size.radius() + 2.5;
                if toroidal_dist_sq(b.x, b.y, a.x, a.y) <= r * r {
                    bullet_consumed[bi] = true;
                    hit_asteroid_indices.push((ai, !b.from_saucer));
                    break;
                }
            }
            if bullet_consumed[bi] {
                continue;
            }
            if !b.from_saucer {
                if let Some(s) = &self.saucer {
                    let r = s.kind.radius() + 2.5;
                    if toroidal_dist_sq(b.x, b.y, s.x, s.y) <= r * r {
                        bullet_consumed[bi] = true;
                        hit_saucer_by_player = true;
                    }
                }
            }
        }

        // Saucer vs asteroid collision
        let mut saucer_hit_asteroid = false;
        if let Some(s) = &self.saucer {
            for (ai, a) in self.players[player_idx].asteroids.iter().enumerate() {
                if hit_asteroid_indices.iter().any(|&(idx, _)| idx == ai) {
                    continue;
                }
                let r = a.size.radius() + s.kind.radius();
                if toroidal_dist_sq(s.x, s.y, a.x, a.y) <= r * r {
                    hit_asteroid_indices.push((ai, false));
                    saucer_hit_asteroid = true;
                    break;
                }
            }
        }

        // Ship collisions (only when alive & not in hyperspace)
        let mut ship_killed = false;
        if ship_alive && self.ship.hyperspace_timer == 0 {
            for (ai, a) in self.players[player_idx].asteroids.iter().enumerate() {
                if hit_asteroid_indices.iter().any(|&(idx, _)| idx == ai) {
                    continue;
                }
                let r = a.size.radius() + SHIP_RADIUS;
                if toroidal_dist_sq(self.ship.x, self.ship.y, a.x, a.y) <= r * r {
                    hit_asteroid_indices.push((ai, true));
                    ship_killed = true;
                    break;
                }
            }
            if !ship_killed {
                if let Some(s) = &self.saucer {
                    let r = s.kind.radius() + SHIP_RADIUS;
                    if toroidal_dist_sq(self.ship.x, self.ship.y, s.x, s.y) <= r * r {
                        hit_saucer_by_player = true;
                        ship_killed = true;
                    }
                }
            }
            if !ship_killed {
                for (bi, b) in self.bullets.iter().enumerate() {
                    if !bullet_consumed[bi] && b.from_saucer {
                        let r = SHIP_RADIUS + 2.5;
                        if toroidal_dist_sq(self.ship.x, self.ship.y, b.x, b.y) <= r * r {
                            bullet_consumed[bi] = true;
                            ship_killed = true;
                            break;
                        }
                    }
                }
            }
        }

        // Remove consumed bullets
        let mut idx = 0;
        self.bullets.retain(|_| {
            let keep = !bullet_consumed[idx];
            idx += 1;
            keep
        });

        // Apply asteroid splits/destruction (descending index order)
        hit_asteroid_indices.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        for (ai, award_points) in hit_asteroid_indices {
            let a = self.players[player_idx].asteroids.swap_remove(ai);
            if award_points {
                self.award_points(player_idx, a.size.points());
            }
            self.explosions.push(ExplosionEffect {
                x: a.x,
                y: a.y,
                frame: 0,
                max_frames: 24,
            });
            self.audio.play_sfx(SfxKind::Explosion(a.size.explosion_size()));

            let child_size = match a.size {
                AsteroidSize::Large => Some(AsteroidSize::Medium),
                AsteroidSize::Medium => Some(AsteroidSize::Small),
                AsteroidSize::Small => None,
            };
            if let Some(csize) = child_size {
                for _ in 0..2 {
                    let ang = self.rand_range(0.0, std::f32::consts::TAU);
                    let base_spd = match csize {
                        AsteroidSize::Medium => self.rand_range(1.4, 2.8),
                        AsteroidSize::Small => self.rand_range(1.9, 3.8),
                        AsteroidSize::Large => 1.5,
                    };
                    let shape_idx = (self.next_rand() as usize) % 4;
                    self.players[player_idx].asteroids.push(Asteroid {
                        x: a.x,
                        y: a.y,
                        vx: ang.cos() * base_spd + a.vx * 0.25,
                        vy: ang.sin() * base_spd + a.vy * 0.25,
                        size: csize,
                        shape_idx,
                    });
                }
            }
        }

        // Apply saucer destruction
        if hit_saucer_by_player || saucer_hit_asteroid {
            if let Some(s) = self.saucer.take() {
                if hit_saucer_by_player {
                    self.award_points(player_idx, s.kind.points());
                }
                self.explosions.push(ExplosionEffect {
                    x: s.x,
                    y: s.y,
                    frame: 0,
                    max_frames: 28,
                });
                self.audio.play_sfx(SfxKind::Explosion(match s.kind {
                    SaucerKind::Large => ExplosionSize::Large,
                    SaucerKind::Small => ExplosionSize::Medium,
                }));
                self.audio.set_saucer(SaucerSound::Off);
                let rocks = self.players[player_idx].asteroids.len();
                self.players[player_idx].saucer_timer = if rocks <= 4 { 380 } else { 640 };
            }
        }

        // Advance explosions
        for e in &mut self.explosions {
            e.frame += 1;
        }
        self.explosions.retain(|e| e.frame < e.max_frames);

        if ship_killed {
            self.kill_player_ship();
        }
    }

    fn spawn_saucer(&mut self, player_idx: usize) {
        let score = self.players[player_idx].score;
        let kind = if score >= 40_000 {
            SaucerKind::Small
        } else if score < 2_000 {
            SaucerKind::Large
        } else {
            let small_chance = ((score - 2_000) as f32 / 38_000.0).clamp(0.15, 1.0);
            if self.rand_f32() < small_chance {
                SaucerKind::Small
            } else {
                SaucerKind::Large
            }
        };

        let from_left = (self.next_rand() & 1) == 0;
        let spd = if kind == SaucerKind::Small { 3.0 } else { 2.2 };
        let y = self.rand_range(70.0, SCREEN_HEIGHT as f32 - 70.0);
        self.saucer = Some(Saucer {
            x: if from_left { -12.0 } else { SCREEN_WIDTH as f32 + 12.0 },
            y,
            vx: if from_left { spd } else { -spd },
            vy: 0.0,
            kind,
            fire_timer: 42,
            steer_timer: 65,
        });
    }

    fn award_points(&mut self, player_idx: usize, pts: u32) {
        let p = &mut self.players[player_idx];
        p.score = (p.score + pts).min(999_990);
        while p.score >= p.next_extra_life {
            p.lives = p.lives.saturating_add(1);
            p.next_extra_life += EXTRA_LIFE_STEP;
            self.audio.play_sfx(SfxKind::ExtraLife);
        }
        if p.score > self.high_score {
            self.high_score = p.score;
        }
    }

    fn kill_player_ship(&mut self) {
        let p = self.cur_player_mut();
        p.lives = p.lives.saturating_sub(1);
        self.ship.thrusting = false;
        self.audio.set_thrust(false);
        self.audio.play_sfx(SfxKind::Explosion(ExplosionSize::Ship));

        self.explosions.push(ExplosionEffect {
            x: self.ship.x,
            y: self.ship.y,
            frame: 0,
            max_frames: 32,
        });

        self.ship_debris.clear();
        for i in 0..5 {
            let ang = self.rand_range(0.0, std::f32::consts::TAU);
            let spd = self.rand_range(0.8, 2.6);
            let spin = self.rand_range(-0.11, 0.11);
            self.ship_debris.push(ShipDebrisSeg {
                x: self.ship.x,
                y: self.ship.y,
                vx: ang.cos() * spd + self.ship.vx * 0.25,
                vy: ang.sin() * spd + self.ship.vy * 0.25,
                angle: self.ship.angle + (i as f32) * 0.9,
                spin,
                length: if i < 2 { 13.0 } else { 8.0 },
            });
        }

        self.mode = GameMode::PlayerDeath;
        self.state_timer = 90;
    }

    pub fn qualifies_for_high_score(&self, score: u32) -> bool {
        if score == 0 {
            return false;
        }
        if self.high_scores.len() < 10 {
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
        self.high_scores.truncate(10);
        if let Some(top) = self.high_scores.first() {
            if top.score > self.high_score {
                self.high_score = top.score;
            }
        }
    }

    // -------------------------------------------------------------------------
    // Quadrascan Vector CRT Software Renderer
    // -------------------------------------------------------------------------

    pub fn render(&mut self) {
        let decay = if self.crt_phosphor { 42 } else { 0 };
        self.gpu.decay_phosphor(&mut self.phosphor, decay);

        self.render_hud();

        match self.mode {
            GameMode::Attract => self.render_attract(),
            GameMode::PlayerBanner => {
                self.render_asteroids_for_current();
                let banner = format!("{} {}", STR_PLAYER, self.current_player + 1);
                self.draw_text_centered(SCREEN_HEIGHT as f32 * 0.38, &banner, 2.0, 14);
            }
            GameMode::Playing => {
                self.render_asteroids_for_current();
                self.render_bullets();
                let saucer = self.saucer.clone();
                self.render_saucer(saucer.as_ref());
                if self.ship.hyperspace_timer == 0 {
                    self.render_ship();
                }
                self.render_explosions();
            }
            GameMode::PlayerDeath => {
                self.render_asteroids_for_current();
                self.render_bullets();
                let saucer = self.saucer.clone();
                self.render_saucer(saucer.as_ref());
                self.render_ship_debris();
                self.render_explosions();
            }
            GameMode::HighScoreEntry => self.render_high_score_entry(),
            GameMode::GameOver => {
                self.render_asteroids_for_current();
                if self.num_players == 2 {
                    let pstr = format!("{} {}", STR_PLAYER, self.current_player + 1);
                    self.draw_text_centered(SCREEN_HEIGHT as f32 * 0.34, &pstr, 1.8, 13);
                }
                self.draw_text_centered(SCREEN_HEIGHT as f32 * 0.45, STR_GAME_OVER, 2.2, 15);
            }
        }

        // Convert phosphor intensity buffer into Quadrascan monochrome P4 RGBA pixels (GPU offloaded when GPU present).
        self.gpu.tonemap_phosphor_p4(
            &self.phosphor,
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
        );
    }

    fn render_hud(&mut self) {
        // Player 1 score (top-left)
        let p1_score = format!("{:02}", self.players[0].score);
        self.draw_text(92.0, 42.0, &p1_score, 1.65, 13);

        // Player 1 lives icons
        let p1_lives = self.players[0].lives.min(8);
        for i in 0..p1_lives {
            let lx = 104.0 + i as f32 * 20.0;
            let ly = 72.0;
            self.draw_segs_transformed(SHIP_SEGS, lx, ly, 0.0, 0.21, 12);
        }

        // High score (top-center)
        let hi_str = format!("{:02}", self.high_score);
        self.draw_text_centered(42.0, &hi_str, 1.35, 11);

        // Player 2 score & lives (top-right, when in 2P mode or P2 has score)
        if self.num_players == 2 || self.players[1].score > 0 {
            let p2_score = format!("{:02}", self.players[1].score);
            let w = p2_score.len() as f32 * FONT_CHAR_ADVANCE as f32 * 1.65;
            self.draw_text(SCREEN_WIDTH as f32 - 92.0 - w, 42.0, &p2_score, 1.65, 13);

            let p2_lives = self.players[1].lives.min(8);
            for i in 0..p2_lives {
                let lx = SCREEN_WIDTH as f32 - 104.0 - i as f32 * 20.0;
                let ly = 72.0;
                self.draw_segs_transformed(SHIP_SEGS, lx, ly, 0.0, 0.21, 12);
            }
        }
    }

    fn render_attract(&mut self) {
        // Live animated vector background: drifting asteroids, flying saucer firing,
        // AI ship thrusting & shooting, and vector shrapnel explosions.
        let len = self.attract_asteroids.len();
        for i in 0..len {
            let a = self.attract_asteroids[i].clone();
            self.draw_asteroid(&a);
        }
        let abullets = self.attract_bullets.clone();
        for b in abullets {
            self.draw_spot(b.x, b.y, 255);
        }
        let s = self.attract_saucer.clone();
        self.render_saucer(s.as_ref());
        if self.attract_ship_respawn == 0 {
            let x = self.attract_ship.x;
            let y = self.attract_ship.y;
            let angle = self.attract_ship.angle;
            let thrust_on = self.attract_ship.thrusting && (self.frame_count % 3 != 0);
            self.draw_wrapped(x, y, 22.0, |this, wx, wy| {
                this.draw_segs_transformed(SHIP_SEGS, wx, wy, angle, SHIP_SCALE, 14);
                if thrust_on {
                    this.draw_segs_transformed(THRUST_SEGS, wx, wy, angle, SHIP_SCALE, 15);
                }
            });
        }
        let aexps = self.attract_explosions.clone();
        for e in aexps {
            let idx = ((e.frame as usize * SHRAPNEL_FRAMES.len()) / e.max_frames.max(1) as usize)
                .min(SHRAPNEL_FRAMES.len() - 1);
            let fade = 1.0 - (e.frame as f32 / e.max_frames as f32) * 0.5;
            let intensity = (240.0 * fade) as u8;
            for &(dx, dy) in &SHRAPNEL_FRAMES[idx] {
                self.draw_spot(e.x + dx as f32 * 0.9, e.y - dy as f32 * 0.9, intensity);
            }
        }

        // Smoothly cycle between:
        // Phase 0: Glowing vector "ASTEROIDS" title + live AI demo
        // Phase 1: "HIGH SCORES" table over live drifting asteroid field (zero copyright/year)
        let show_scores = (self.frame_count / 390) % 2 == 1;
        if show_scores {
            self.draw_text_centered(172.0, STR_HIGH_SCORES, 2.0, 15);
            if self.high_scores.is_empty() {
                const DEFAULT_ATTRACT_SCORES: [(u32, &str); 5] = [
                    (10_000, "ACE"),
                    (8_500, "VEC"),
                    (7_200, "RAY"),
                    (5_400, "MAX"),
                    (3_600, "ZAP"),
                ];
                for (idx, (sc, init)) in DEFAULT_ATTRACT_SCORES.iter().enumerate() {
                    let row_y = 236.0 + idx as f32 * 40.0;
                    let line = format!("{:2}  {:6}  {}", idx + 1, sc, init);
                    self.draw_text_centered(row_y, &line, 1.55, 13);
                }
            } else {
                let entries = self.high_scores.clone();
                for (idx, entry) in entries.iter().enumerate() {
                    let row_y = 228.0 + idx as f32 * 36.0;
                    let initials: String = entry.initials.iter().collect();
                    let line = format!("{:2}  {:6}  {}", idx + 1, entry.score, initials);
                    self.draw_text_centered(row_y, &line, 1.45, 13);
                }
            }
        } else {
            // Glowing double-stroked vector "ASTEROIDS" title
            self.draw_text_centered(186.0, "ASTEROIDS", 4.6, 11);
            self.draw_text_centered(183.0, "ASTEROIDS", 4.6, 15);
        }

        // Blinking PRESS 1P OR 2P START / INSERT COIN prompt
        if (self.frame_count / 24) % 2 == 0 {
            let prompt = if self.free_play || self.credits > 0 {
                "PRESS 1P OR 2P START"
            } else {
                "INSERT COIN"
            };
            self.draw_text_centered(SCREEN_HEIGHT as f32 - 96.0, prompt, 1.75, 15);
        }

        // Coinage / Free Play banner at bottom (no copyright/company/year)
        let coin_str = if self.free_play {
            STR_FREE_PLAY.to_string()
        } else if self.credits > 0 {
            format!("CREDITS {:02}", self.credits)
        } else {
            STR_1_COIN_1_PLAY.to_string()
        };
        self.draw_text_centered(SCREEN_HEIGHT as f32 - 48.0, &coin_str, 1.3, 12);
    }

    fn render_high_score_entry(&mut self) {
        let Some(prompt) = self.hs_prompt.clone() else {
            return;
        };
        let player_hdr = format!("{} {}", STR_PLAYER, prompt.player_idx + 1);
        self.draw_text_centered(135.0, &player_hdr, 1.7, 14);
        self.draw_text_centered(195.0, STR_ONE_OF_TEN_BEST, 1.45, 13);
        self.draw_text_centered(245.0, STR_ENTER_INITIALS, 1.45, 13);
        self.draw_text_centered(295.0, STR_PUSH_ROTATE, 1.25, 11);
        self.draw_text_centered(335.0, STR_PUSH_HYPERSPACE, 1.25, 11);

        // Large 3 initials with blinking underline on active slot
        let scale = 3.2;
        let advance = FONT_CHAR_ADVANCE as f32 * scale;
        let total_w = 3.0 * advance;
        let base_x = (SCREEN_WIDTH as f32 - total_w) * 0.5 + 8.0;
        let base_y = 470.0;
        for (i, &ch) in prompt.initials.iter().enumerate() {
            let cx = base_x + i as f32 * advance;
            let glyph = glyph_for_char(ch);
            for seg in glyph {
                self.draw_vector_line(
                    cx + seg.x0 as f32 * scale,
                    base_y - seg.y0 as f32 * scale,
                    cx + seg.x1 as f32 * scale,
                    base_y - seg.y1 as f32 * scale,
                    15,
                );
            }
            if i != prompt.cursor || (self.frame_count / 12) % 2 == 0 {
                self.draw_vector_line(cx, base_y + 10.0, cx + 8.0 * scale, base_y + 10.0, 14);
            }
        }
    }

    fn render_asteroids_for_current(&mut self) {
        let count = self.players[self.current_player].asteroids.len();
        for i in 0..count {
            let a = self.players[self.current_player].asteroids[i].clone();
            self.draw_asteroid(&a);
        }
    }

    fn draw_asteroid(&mut self, a: &Asteroid) {
        let segs = ASTEROID_SHAPES[a.shape_idx % ASTEROID_SHAPES.len()];
        let scale = a.size.scale();
        let margin = a.size.radius() + 6.0;
        self.draw_wrapped(a.x, a.y, margin, |this, wx, wy| {
            this.draw_segs_transformed(segs, wx, wy, 0.0, scale, 11);
        });
    }

    fn render_ship(&mut self) {
        let x = self.ship.x;
        let y = self.ship.y;
        let angle = self.ship.angle;
        let thrust_on = self.ship.thrusting && (self.frame_count % 3 != 0);
        self.draw_wrapped(x, y, 22.0, |this, wx, wy| {
            this.draw_segs_transformed(SHIP_SEGS, wx, wy, angle, SHIP_SCALE, 14);
            if thrust_on {
                this.draw_segs_transformed(THRUST_SEGS, wx, wy, angle, SHIP_SCALE, 15);
            }
        });
    }

    fn render_ship_debris(&mut self) {
        let debris = self.ship_debris.clone();
        for d in debris {
            let dx = d.angle.cos() * d.length;
            let dy = d.angle.sin() * d.length;
            self.draw_vector_line(d.x - dx, d.y - dy, d.x + dx, d.y + dy, 12);
        }
    }

    fn render_saucer(&mut self, saucer: Option<&Saucer>) {
        let Some(s) = saucer else {
            return;
        };
        let scale = s.kind.scale();
        self.draw_segs_transformed(SAUCER_SEGS, s.x, s.y, 0.0, scale, 14);
    }

    fn render_bullets(&mut self) {
        let bullets = self.bullets.clone();
        for b in bullets {
            self.draw_spot(b.x, b.y, 255);
        }
    }

    fn render_explosions(&mut self) {
        let exps = self.explosions.clone();
        for e in exps {
            let idx = ((e.frame as usize * SHRAPNEL_FRAMES.len()) / e.max_frames.max(1) as usize)
                .min(SHRAPNEL_FRAMES.len() - 1);
            let fade = 1.0 - (e.frame as f32 / e.max_frames as f32) * 0.5;
            let intensity = (240.0 * fade) as u8;
            for &(dx, dy) in &SHRAPNEL_FRAMES[idx] {
                self.draw_spot(e.x + dx as f32 * 0.9, e.y - dy as f32 * 0.9, intensity);
            }
        }
    }

    fn draw_wrapped(&mut self, x: f32, y: f32, margin: f32, mut f: impl FnMut(&mut Self, f32, f32)) {
        let w = SCREEN_WIDTH as f32;
        let h = SCREEN_HEIGHT as f32;
        let xs: [f32; 3] = if x < margin {
            [x, x + w, f32::NAN]
        } else if x > w - margin {
            [x, x - w, f32::NAN]
        } else {
            [x, f32::NAN, f32::NAN]
        };
        let ys: [f32; 3] = if y < margin {
            [y, y + h, f32::NAN]
        } else if y > h - margin {
            [y, y - h, f32::NAN]
        } else {
            [y, f32::NAN, f32::NAN]
        };

        for &wx in &xs {
            if wx.is_nan() {
                continue;
            }
            for &wy in &ys {
                if wy.is_nan() {
                    continue;
                }
                f(self, wx, wy);
            }
        }
    }

    fn draw_segs_transformed(
        &mut self,
        segs: &[VecSeg],
        cx: f32,
        cy: f32,
        angle: f32,
        scale: f32,
        base_z: u8,
    ) {
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        for seg in segs {
            let lx0 = seg.x0 as f32 * scale;
            let ly0 = seg.y0 as f32 * scale;
            let lx1 = seg.x1 as f32 * scale;
            let ly1 = seg.y1 as f32 * scale;

            let x0 = cx + lx0 * cos_a + ly0 * sin_a;
            let y0 = cy + lx0 * sin_a - ly0 * cos_a;
            let x1 = cx + lx1 * cos_a + ly1 * sin_a;
            let y1 = cy + lx1 * sin_a - ly1 * cos_a;

            let z = seg.z.max(base_z);
            self.draw_vector_line(x0, y0, x1, y1, z);
        }
    }

    pub fn draw_text(&mut self, x: f32, y: f32, text: &str, scale: f32, z: u8) {
        let mut cursor_x = x;
        let adv = FONT_CHAR_ADVANCE as f32 * scale;
        for ch in text.chars() {
            let glyph = glyph_for_char(ch);
            for seg in glyph {
                self.draw_vector_line(
                    cursor_x + seg.x0 as f32 * scale,
                    y - seg.y0 as f32 * scale,
                    cursor_x + seg.x1 as f32 * scale,
                    y - seg.y1 as f32 * scale,
                    z,
                );
            }
            cursor_x += adv;
        }
    }

    pub fn draw_text_centered(&mut self, y: f32, text: &str, scale: f32, z: u8) {
        if text.is_empty() {
            return;
        }
        let adv = FONT_CHAR_ADVANCE as f32 * scale;
        let width = (text.len().saturating_sub(1)) as f32 * adv + 8.0 * scale;
        let x = (SCREEN_WIDTH as f32 - width) * 0.5;
        self.draw_text(x, y, text, scale, z);
    }

    #[inline]
    fn plot_additive(&mut self, ix: i32, iy: i32, val: u8) {
        if ix < 0 || iy < 0 || ix >= SCREEN_WIDTH as i32 || iy >= SCREEN_HEIGHT as i32 {
            return;
        }
        let idx = iy as usize * SCREEN_WIDTH + ix as usize;
        self.phosphor[idx] = self.phosphor[idx].saturating_add(val);
    }

    fn draw_spot(&mut self, x: f32, y: f32, intensity: u8) {
        let ix = x.round() as i32;
        let iy = y.round() as i32;
        let halo = intensity / 3;
        self.plot_additive(ix, iy, intensity);
        self.plot_additive(ix - 1, iy, intensity / 2);
        self.plot_additive(ix + 1, iy, intensity / 2);
        self.plot_additive(ix, iy - 1, intensity / 2);
        self.plot_additive(ix, iy + 1, intensity / 2);
        self.plot_additive(ix - 1, iy - 1, halo);
        self.plot_additive(ix + 1, iy - 1, halo);
        self.plot_additive(ix - 1, iy + 1, halo);
        self.plot_additive(ix + 1, iy + 1, halo);
    }

    fn draw_vector_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, z: u8) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
        let brightness = ((z.clamp(1, 15) as f32 / 15.0) * 235.0 + 20.0).min(255.0);
        let halo_b = (brightness * 0.22) as u8;

        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let px = x0 + dx * t;
            let py = y0 + dy * t;
            let ix = px.floor() as i32;
            let iy = py.floor() as i32;
            let fx = px - ix as f32;
            let fy = py - iy as f32;

            let w00 = ((1.0 - fx) * (1.0 - fy) * brightness) as u8;
            let w10 = (fx * (1.0 - fy) * brightness) as u8;
            let w01 = ((1.0 - fx) * fy * brightness) as u8;
            let w11 = (fx * fy * brightness) as u8;

            self.plot_additive(ix, iy, w00);
            self.plot_additive(ix + 1, iy, w10);
            self.plot_additive(ix, iy + 1, w01);
            self.plot_additive(ix + 1, iy + 1, w11);

            if i % 2 == 0 {
                self.plot_additive(ix - 1, iy, halo_b);
                self.plot_additive(ix + 2, iy, halo_b);
                self.plot_additive(ix, iy - 1, halo_b);
                self.plot_additive(ix, iy + 2, halo_b);
            }
        }
    }
}

#[inline]
fn wrap_x(x: f32) -> f32 {
    x.rem_euclid(SCREEN_WIDTH as f32)
}

#[inline]
fn wrap_y(y: f32) -> f32 {
    y.rem_euclid(SCREEN_HEIGHT as f32)
}

#[inline]
fn toroidal_delta(x0: f32, y0: f32, x1: f32, y1: f32) -> (f32, f32) {
    let w = SCREEN_WIDTH as f32;
    let h = SCREEN_HEIGHT as f32;
    let mut dx = x1 - x0;
    let mut dy = y1 - y0;
    if dx > w * 0.5 {
        dx -= w;
    } else if dx < -w * 0.5 {
        dx += w;
    }
    if dy > h * 0.5 {
        dy -= h;
    } else if dy < -h * 0.5 {
        dy += h;
    }
    (dx, dy)
}

#[inline]
fn toroidal_dist_sq(x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let (dx, dy) = toroidal_delta(x0, y0, x1, y1);
    dx * dx + dy * dy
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
