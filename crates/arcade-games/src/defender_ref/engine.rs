#![allow(dead_code, unused_imports, clippy::all)]
//! Complete native Rust clone of Williams Defender (1980).
//!
//! Implements the 304x256 bitmap arcade display with 2432px wrap-around world,
//! authentic 4bpp ROM sprites & 16-color palette, live top Scanner minimap,
//! smooth directional + thrust/reverse flight, horizontal streak lasers,
//! Smart Bombs, Hyperspace, 10 Humanoids with abduction/mid-air catch/drop rescue,
//! Planet Explosion (Mutant Space), Lander/Mutant/Bomber/Pod/Swarmer/Baiter AI,
//! Wave Completion Humanoid Bonus, extra life + smart bomb every 10,000 pts,
//! 1P/2P alternating play, Hall of Fame initial entry, and Attract mode.

use crate::defender_ref::assets::{
    glyph_5x7, BAITER_FRAMES, BASE_PALETTE, BOMBER_FRAMES, HUMANOID_FRAMES, LANDER_FRAMES,
    MINE_FRAMES, POD_FRAMES, SPR_LIFE_ICON, SPR_MUTANT, SPR_SCORE_250, SPR_SCORE_500,
    SPR_SHIP_LEFT, SPR_SHIP_RIGHT, SPR_SMART_BOMB, SPR_SWARMER, Sprite4,
};
use crate::defender_ref::audio::{DefenderAudio, SfxKind};

pub const SCREEN_WIDTH: usize = 304;
pub const SCREEN_HEIGHT: usize = 256;
pub const HUD_HEIGHT: usize = 32;
pub const WORLD_WIDTH: f32 = 2432.0; // 8 screens wide

const EXTRA_LIFE_STEP: u32 = 10_000;
const START_LIVES: u8 = 3;
const START_BOMBS: u8 = 3;
const MAX_LASERS: usize = 4;
const MAX_SHIP_SPEED: f32 = 5.4;
const SHIP_ACCEL: f32 = 0.42;
const SHIP_DRAG: f32 = 0.955;
const SHIP_VERT_SPEED: f32 = 2.6;

/// All arcade inputs for a single 60 Hz simulation frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub reverse: bool,
    pub fire: bool,
    pub smart_bomb: bool,
    pub hyperspace: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_reverse: bool,
    pub p2_fire: bool,
    pub p2_smart_bomb: bool,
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
    WaveBonus,
    HighScoreEntry,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Lander,
    Mutant,
    Bomber,
    Pod,
    Swarmer,
    Baiter,
}

impl EnemyKind {
    pub fn points(self) -> u32 {
        match self {
            Self::Lander => 150,
            Self::Mutant => 150,
            Self::Bomber => 250,
            Self::Pod => 1000,
            Self::Swarmer => 150,
            Self::Baiter => 200,
        }
    }

    pub fn scanner_color(self) -> [u8; 3] {
        match self {
            Self::Lander => [0, 230, 0],
            Self::Mutant => [220, 70, 255],
            Self::Bomber => [80, 140, 255],
            Self::Pod => [0, 240, 255],
            Self::Swarmer => [255, 50, 50],
            Self::Baiter => [255, 240, 60],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub warp_timer: u16,
    pub fire_timer: u16,
    pub abduct_target: Option<usize>,
    pub carrying_humanoid: Option<usize>,
    pub phase: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HumanoidState {
    Walking,
    Abducted(u32), // enemy id
    Falling { start_y_i16: i16 },
    CarriedByPlayer,
    Dead,
}

#[derive(Clone, Debug)]
pub struct Humanoid {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub state: HumanoidState,
}

#[derive(Clone, Debug)]
pub struct LaserBeam {
    pub x: f32,
    pub y: f32,
    pub dir: f32, // +1.0 or -1.0
    pub ttl: u16,
}

#[derive(Clone, Debug)]
pub struct EnemyShot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ttl: u16,
    pub is_mine: bool,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub color: [u8; 3],
    pub ttl: u16,
}

#[derive(Clone, Debug)]
pub struct ScorePopup {
    pub x: f32,
    pub y: f32,
    pub sprite: Sprite4,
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
    pub smart_bombs: u8,
    pub wave: u16,
    pub planet_destroyed: bool,
    pub humanoids: Vec<Humanoid>,
    pub enemies: Vec<Enemy>,
    pub wave_timer: u16,
    pub pending_landers: u8,
    pub spawn_timer: u16,
    pub baiter_timer: u16,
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
            smart_bombs: START_BOMBS,
            wave: 1,
            planet_destroyed: false,
            humanoids: Vec::new(),
            enemies: Vec::new(),
            wave_timer: 0,
            pending_landers: 0,
            spawn_timer: 0,
            baiter_timer: 2100,
            high_score_checked: false,
        }
    }

    pub fn alive_humanoids(&self) -> usize {
        self.humanoids
            .iter()
            .filter(|h| h.state != HumanoidState::Dead)
            .count()
    }
}

#[derive(Clone, Debug)]
pub struct HighScorePrompt {
    pub player_idx: usize,
    pub initials: [char; 3],
    pub cursor: usize,
    pub repeat_cooldown: u8,
}

#[derive(Clone, Copy)]
struct Star {
    x: f32,
    y: usize,
    color_idx: u8,
}

/// Complete native Williams Defender simulation, audio & 304x256 RGB renderer.
pub struct DefenderGame {
    pub mode: GameMode,
    pub free_play: bool,
    pub credits: u8,
    pub num_players: u8,
    pub current_player: usize,
    pub players: [PlayerState; 2],
    pub high_score: u32,
    pub high_scores: Vec<HighScoreEntry>,

    pub ship_x: f32,
    pub ship_y: f32,
    pub ship_vx: f32,
    pub ship_facing: f32, // +1.0 right, -1.0 left
    pub ship_thrusting: bool,
    pub camera_x: f32,
    pub camera_lead: f32,
    pub carrying_humanoid: Option<usize>,

    pub lasers: Vec<LaserBeam>,
    pub shots: Vec<EnemyShot>,
    pub particles: Vec<Particle>,
    pub popups: Vec<ScorePopup>,
    pub hs_prompt: Option<HighScorePrompt>,

    pub flash_timer: u16,
    pub state_timer: u16,
    pub frame_count: u64,
    next_enemy_id: u32,

    terrain: Vec<f32>,
    stars: Vec<Star>,

    pub framebuffer: Vec<u8>,
    pub audio: DefenderAudio,
    pub audio_samples: Vec<f32>,

    rng_state: u32,
    prev_inputs: GameInputs,
}

impl DefenderGame {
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
            ship_x: 400.0,
            ship_y: 128.0,
            ship_vx: 0.0,
            ship_facing: 1.0,
            ship_thrusting: false,
            camera_x: 324.0,
            camera_lead: 76.0,
            carrying_humanoid: None,
            lasers: Vec::new(),
            shots: Vec::new(),
            particles: Vec::new(),
            popups: Vec::new(),
            hs_prompt: None,
            flash_timer: 0,
            state_timer: 0,
            frame_count: 0,
            next_enemy_id: 1,
            terrain: Vec::new(),
            stars: Vec::new(),
            framebuffer: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            audio: DefenderAudio::new(),
            audio_samples: Vec::new(),
            rng_state: 0xDEFE_1980,
            prev_inputs: GameInputs::default(),
        };
        game.generate_terrain_and_stars();
        game.init_player_wave(0, 1, true);
        game.render();
        game
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.num_players = 1;
        self.current_player = 0;
        self.players = [PlayerState::new(), PlayerState::new()];
        self.ship_x = 400.0;
        self.ship_y = 128.0;
        self.ship_vx = 0.0;
        self.ship_facing = 1.0;
        self.ship_thrusting = false;
        self.camera_lead = 76.0;
        self.camera_x = wrap_world_x(self.ship_x - self.camera_lead);
        self.carrying_humanoid = None;
        self.lasers.clear();
        self.shots.clear();
        self.particles.clear();
        self.popups.clear();
        self.hs_prompt = None;
        self.flash_timer = 0;
        self.audio.stop_all();
        self.init_player_wave(0, 1, true);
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

    fn rand_f32(&mut self) -> f32 {
        (self.next_rand() & 0x00FF_FFFF) as f32 / 16_777_216.0
    }

    fn rand_range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.rand_f32()
    }

    fn generate_terrain_and_stars(&mut self) {
        // 304 samples over 2432 px (8 px per sample) creating continuous jagged mountains
        let n = (WORLD_WIDTH as usize) / 8;
        self.terrain = vec![232.0; n];
        let mut h = 228.0f32;
        let mut slope = -1.8f32;
        for i in 0..n {
            if i % 6 == 0 {
                slope = self.rand_range(-4.2, 4.2);
            }
            h = (h + slope).clamp(198.0, 246.0);
            self.terrain[i] = h;
        }
        // Smooth closure back to index 0
        let first = self.terrain[0];
        let last = self.terrain[n - 1];
        for k in 0..8 {
            let t = (k + 1) as f32 / 9.0;
            self.terrain[n - 8 + k] = last * (1.0 - t) + first * t;
        }

        self.stars.clear();
        for _ in 0..72 {
            let x = self.rand_range(0.0, WORLD_WIDTH);
            let y = 36 + (self.next_rand() as usize % 175);
            let color_idx = match self.next_rand() % 5 {
                0 => 9,  // white
                1 => 10, // cyan
                2 => 4,  // yellow
                3 => 8,  // magenta
                _ => 6,  // silver
            };
            self.stars.push(Star { x, y, color_idx });
        }
    }

    pub fn terrain_height_at(&self, world_x: f32) -> f32 {
        if self.cur_player().planet_destroyed {
            return (SCREEN_HEIGHT - 8) as f32;
        }
        let wx = wrap_world_x(world_x);
        let fidx = wx / 8.0;
        let i0 = (fidx.floor() as usize) % self.terrain.len();
        let i1 = (i0 + 1) % self.terrain.len();
        let t = fidx - fidx.floor();
        self.terrain[i0] * (1.0 - t) + self.terrain[i1] * t
    }

    fn alloc_enemy_id(&mut self) -> u32 {
        let id = self.next_enemy_id;
        self.next_enemy_id = self.next_enemy_id.wrapping_add(1).max(1);
        id
    }

    fn init_player_wave(&mut self, player_idx: usize, wave: u16, reset_humanoids: bool) {
        self.players[player_idx].wave = wave;
        if reset_humanoids {
            let mut h_list = Vec::with_capacity(10);
            for i in 0..10 {
                let hx = (i as f32 + 0.5) * (WORLD_WIDTH / 10.0);
                let hy = self.terrain_height_at(hx) - 8.0;
                h_list.push(Humanoid {
                    x: hx,
                    y: hy,
                    vx: if i % 2 == 0 { 0.14 } else { -0.14 },
                    vy: 0.0,
                    state: HumanoidState::Walking,
                });
            }
            self.players[player_idx].humanoids = h_list;
            self.players[player_idx].planet_destroyed = false;
        } else if self.players[player_idx].planet_destroyed && wave % 5 == 1 {
            // Every 5th wave restores the planet and 10 humanoids!
            self.players[player_idx].planet_destroyed = false;
            self.init_player_wave(player_idx, wave, true);
            return;
        }

        self.players[player_idx].enemies.clear();
        self.players[player_idx].wave_timer = 0;
        self.players[player_idx].baiter_timer = 2000;

        let total_landers = (8 + (wave.min(8) as usize - 1) * 2) as u8;
        let initial_landers = total_landers.min(5);
        self.players[player_idx].pending_landers = total_landers - initial_landers;
        self.players[player_idx].spawn_timer = 240;

        let bombers = (2 + (wave.min(6) as usize) / 2).min(6);
        let pods = (1 + (wave.min(6) as usize) / 2).min(5);

        let mut spawned = Vec::new();
        for _ in 0..initial_landers {
            let ex = self.rand_range(0.0, WORLD_WIDTH);
            let ey = self.rand_range(44.0, 120.0);
            let dir = if (self.next_rand() & 1) == 0 { 1.0 } else { -1.0 };
            let id = self.alloc_enemy_id();
            let kind = if self.players[player_idx].planet_destroyed {
                EnemyKind::Mutant
            } else {
                EnemyKind::Lander
            };
            spawned.push(Enemy {
                id,
                kind,
                x: ex,
                y: ey,
                vx: dir * 1.15,
                vy: 0.3,
                warp_timer: 24,
                fire_timer: 90 + (self.next_rand() % 90) as u16,
                abduct_target: None,
                carrying_humanoid: None,
                phase: self.rand_range(0.0, std::f32::consts::TAU),
            });
        }
        for _ in 0..bombers {
            let ex = self.rand_range(0.0, WORLD_WIDTH);
            let ey = self.rand_range(50.0, 180.0);
            let dir = if (self.next_rand() & 1) == 0 { 1.0 } else { -1.0 };
            let id = self.alloc_enemy_id();
            spawned.push(Enemy {
                id,
                kind: EnemyKind::Bomber,
                x: ex,
                y: ey,
                vx: dir * 1.0,
                vy: 0.0,
                warp_timer: 24,
                fire_timer: 70 + (self.next_rand() % 80) as u16,
                abduct_target: None,
                carrying_humanoid: None,
                phase: self.rand_range(0.0, std::f32::consts::TAU),
            });
        }
        for _ in 0..pods {
            let ex = self.rand_range(0.0, WORLD_WIDTH);
            let ey = self.rand_range(50.0, 170.0);
            let ang = self.rand_range(0.0, std::f32::consts::TAU);
            let id = self.alloc_enemy_id();
            spawned.push(Enemy {
                id,
                kind: EnemyKind::Pod,
                x: ex,
                y: ey,
                vx: ang.cos() * 0.55,
                vy: ang.sin() * 0.35,
                warp_timer: 24,
                fire_timer: 999,
                abduct_target: None,
                carrying_humanoid: None,
                phase: 0.0,
            });
        }
        self.players[player_idx].enemies = spawned;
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
        self.init_player_wave(0, 1, true);
        if two_players {
            self.init_player_wave(1, 1, true);
        }
        self.reset_ship_for_turn();
        self.hs_prompt = None;
        self.flash_timer = 0;
        self.audio.stop_all();
        self.mode = GameMode::PlayerBanner;
        self.state_timer = 70;
        true
    }

    fn reset_ship_for_turn(&mut self) {
        self.ship_x = 400.0;
        self.ship_y = 128.0;
        self.ship_vx = 0.0;
        self.ship_facing = 1.0;
        self.ship_thrusting = false;
        self.camera_lead = 76.0;
        self.camera_x = wrap_world_x(self.ship_x - self.camera_lead);
        self.carrying_humanoid = None;
        self.lasers.clear();
        self.shots.clear();
        self.particles.clear();
        self.popups.clear();
    }

    /// Advances simulation by one 60 Hz frame, synthesizing audio & rendering RGB pixels.
    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);
        if self.flash_timer > 0 {
            self.flash_timer -= 1;
        }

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
            GameMode::WaveBonus => self.step_wave_bonus(),
            GameMode::HighScoreEntry => self.step_high_score_entry(inputs),
            GameMode::GameOver => self.step_game_over(),
        }

        self.audio.step_frame_audio(&mut self.audio_samples);
        self.render();
        self.prev_inputs = inputs;
    }

    fn step_attract(&mut self) {
        self.audio.set_thrust(false);
        self.camera_x = wrap_world_x(self.camera_x + 1.2);
        self.step_humanoids(false);
        self.step_enemies(false);
    }

    fn step_player_banner(&mut self) {
        self.audio.set_thrust(false);
        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.state_timer == 0 {
            self.mode = GameMode::Playing;
            self.audio.play_sfx(SfxKind::WarpIn);
        }
    }

    fn active_controls(
        &self,
        inputs: GameInputs,
    ) -> (bool, bool, bool, bool, bool, bool, bool, bool) {
        let p2 = self.num_players == 2 && self.current_player == 1;
        if p2 {
            let up = inputs.p2_up || inputs.up;
            let dn = inputs.p2_down || inputs.down;
            let lt = inputs.p2_left || inputs.left;
            let rt = inputs.p2_right || inputs.right;
            let rev = (inputs.p2_reverse && !self.prev_inputs.p2_reverse)
                || (inputs.reverse && !self.prev_inputs.reverse);
            let fire = (inputs.p2_fire && !self.prev_inputs.p2_fire)
                || (inputs.fire && !self.prev_inputs.fire);
            let bomb = (inputs.p2_smart_bomb && !self.prev_inputs.p2_smart_bomb)
                || (inputs.smart_bomb && !self.prev_inputs.smart_bomb);
            let hyp = (inputs.p2_hyperspace && !self.prev_inputs.p2_hyperspace)
                || (inputs.hyperspace && !self.prev_inputs.hyperspace);
            (up, dn, lt, rt, rev, fire, bomb, hyp)
        } else {
            (
                inputs.up,
                inputs.down,
                inputs.left,
                inputs.right,
                inputs.reverse && !self.prev_inputs.reverse,
                inputs.fire && !self.prev_inputs.fire,
                inputs.smart_bomb && !self.prev_inputs.smart_bomb,
                inputs.hyperspace && !self.prev_inputs.hyperspace,
            )
        }
    }

    fn step_playing(&mut self, inputs: GameInputs) {
        let (up, down, left, right, rev_edge, fire_edge, bomb_edge, hyper_edge) =
            self.active_controls(inputs);

        if rev_edge {
            self.ship_facing = -self.ship_facing;
        }

        // 1. Horizontal flight + facing
        self.ship_thrusting = false;
        if left && !right {
            self.ship_facing = -1.0;
            self.ship_vx -= SHIP_ACCEL;
            self.ship_thrusting = true;
        } else if right && !left {
            self.ship_facing = 1.0;
            self.ship_vx += SHIP_ACCEL;
            self.ship_thrusting = true;
        }
        self.ship_vx = (self.ship_vx * SHIP_DRAG).clamp(-MAX_SHIP_SPEED, MAX_SHIP_SPEED);
        self.ship_x = wrap_world_x(self.ship_x + self.ship_vx);
        self.audio.set_thrust(self.ship_thrusting);

        // Vertical flight
        if up && !down {
            self.ship_y = (self.ship_y - SHIP_VERT_SPEED).max(HUD_HEIGHT as f32 + 4.0);
        } else if down && !up {
            self.ship_y = (self.ship_y + SHIP_VERT_SPEED).min((SCREEN_HEIGHT - 10) as f32);
        }

        // Smooth camera lead based on facing direction
        let target_lead = if self.ship_facing > 0.0 { 76.0 } else { 212.0 };
        self.camera_lead += (target_lead - self.camera_lead) * 0.14;
        self.camera_x = wrap_world_x(self.ship_x - self.camera_lead);

        // 2. Fire horizontal laser
        if fire_edge && self.lasers.len() < MAX_LASERS {
            let muzzle_x = if self.ship_facing > 0.0 {
                self.ship_x + 15.0
            } else {
                self.ship_x - 2.0
            };
            self.lasers.push(LaserBeam {
                x: wrap_world_x(muzzle_x),
                y: self.ship_y + 3.0,
                dir: self.ship_facing,
                ttl: 18,
            });
            self.audio.play_sfx(SfxKind::Laser);
        }

        // 3. Smart Bomb (clears all on-screen enemies and shots!)
        if bomb_edge && self.cur_player().smart_bombs > 0 {
            self.cur_player_mut().smart_bombs -= 1;
            self.activate_smart_bomb();
        }

        // 4. Hyperspace
        if hyper_edge {
            self.ship_x = self.rand_range(0.0, WORLD_WIDTH);
            self.ship_y = self.rand_range(48.0, 210.0);
            self.ship_vx = 0.0;
            self.camera_x = wrap_world_x(self.ship_x - self.camera_lead);
            self.flash_timer = 5;
            self.audio.play_sfx(SfxKind::Hyperspace);
            if (self.next_rand() % 8) == 0 {
                self.trigger_player_death();
                return;
            }
        }

        // 5. Update lasers & collisions
        self.step_lasers();

        // 6. Staggered Lander reinforcements & Baiter timer
        let cur = self.current_player;
        self.players[cur].wave_timer = self.players[cur].wave_timer.saturating_add(1);
        if self.players[cur].pending_landers > 0 {
            if self.players[cur].spawn_timer > 0 {
                self.players[cur].spawn_timer -= 1;
            } else {
                let batch = self.players[cur].pending_landers.min(4);
                self.players[cur].pending_landers -= batch;
                self.players[cur].spawn_timer = 260;
                for _ in 0..batch {
                    let ex = self.rand_range(0.0, WORLD_WIDTH);
                    let ey = self.rand_range(44.0, 110.0);
                    let dir = if (self.next_rand() & 1) == 0 { 1.0 } else { -1.0 };
                    let id = self.alloc_enemy_id();
                    let kind = if self.players[cur].planet_destroyed {
                        EnemyKind::Mutant
                    } else {
                        EnemyKind::Lander
                    };
                    self.players[cur].enemies.push(Enemy {
                        id,
                        kind,
                        x: ex,
                        y: ey,
                        vx: dir * 1.2,
                        vy: 0.3,
                        warp_timer: 24,
                        fire_timer: 80,
                        abduct_target: None,
                        carrying_humanoid: None,
                        phase: 0.0,
                    });
                }
                self.audio.play_sfx(SfxKind::WarpIn);
            }
        }

        if self.players[cur].baiter_timer > 0 {
            self.players[cur].baiter_timer -= 1;
        } else {
            self.players[cur].baiter_timer = 900;
            let bx = wrap_world_x(self.ship_x + if (self.next_rand() & 1) == 0 { 130.0 } else { -130.0 });
            let by = self.rand_range(48.0, 190.0);
            let id = self.alloc_enemy_id();
            self.players[cur].enemies.push(Enemy {
                id,
                kind: EnemyKind::Baiter,
                x: bx,
                y: by,
                vx: 0.0,
                vy: 0.0,
                warp_timer: 18,
                fire_timer: 50,
                abduct_target: None,
                carrying_humanoid: None,
                phase: 0.0,
            });
            self.audio.play_sfx(SfxKind::WarpIn);
        }

        // 7. Update humanoids, enemies, shots, particles
        self.step_humanoids(true);
        self.step_enemies(true);
        self.step_shots();
        self.step_effects();

        // 8. Check player death
        if self.check_player_death() {
            self.trigger_player_death();
            return;
        }

        // 9. Wave completion (all non-Baiter enemies + pending Landers cleared)
        let wave_enemies_left = self.cur_player().pending_landers > 0
            || self
                .cur_player()
                .enemies
                .iter()
                .any(|e| e.kind != EnemyKind::Baiter);
        if !wave_enemies_left {
            self.cur_player_mut().enemies.clear();
            self.lasers.clear();
            self.shots.clear();
            self.audio.set_thrust(false);
            let alive_h = self.cur_player().alive_humanoids() as u32;
            let per_h = (100 * (self.cur_player().wave as u32).min(5)).min(500);
            self.award_points(self.current_player, alive_h * per_h);
            self.mode = GameMode::WaveBonus;
            self.state_timer = 150;
            self.audio.play_sfx(SfxKind::ExtraLife);
        }
    }

    pub fn activate_smart_bomb(&mut self) {
        self.flash_timer = 8;
        self.audio.play_sfx(SfxKind::SmartBomb);
        let cam = self.camera_x;
        let mut destroyed = Vec::new();
        let mut kept = Vec::new();
        for e in self.cur_player().enemies.clone() {
            let sx = world_to_screen_x(e.x, cam);
            if (-16.0..=(SCREEN_WIDTH as f32 + 16.0)).contains(&sx) {
                destroyed.push(e);
            } else {
                kept.push(e);
            }
        }
        self.cur_player_mut().enemies = kept;
        for e in destroyed {
            self.on_enemy_destroyed(e, false);
        }
        self.shots.retain(|s| {
            let sx = world_to_screen_x(s.x, cam);
            !(-8.0..=(SCREEN_WIDTH as f32 + 8.0)).contains(&sx)
        });
    }

    fn step_lasers(&mut self) {
        let mut kept_lasers = Vec::with_capacity(self.lasers.len());
        let lasers = std::mem::take(&mut self.lasers);
        for mut l in lasers {
            l.x = wrap_world_x(l.x + l.dir * 14.5);
            l.ttl = l.ttl.saturating_sub(1);
            if l.ttl == 0 {
                continue;
            }

            let cur = self.current_player;
            let mut hit_idx = None;
            for (i, e) in self.players[cur].enemies.iter().enumerate() {
                if e.warp_timer > 0 {
                    continue;
                }
                let dx = shortest_world_dx(e.x + 5.0, l.x);
                if dx.abs() < 26.0 && (l.y - (e.y + 4.0)).abs() < 7.5 {
                    hit_idx = Some(i);
                    break;
                }
            }

            if let Some(idx) = hit_idx {
                let e = self.players[cur].enemies.swap_remove(idx);
                self.on_enemy_destroyed(e, true);
            } else {
                kept_lasers.push(l);
            }
        }
        self.lasers = kept_lasers;
    }

    fn on_enemy_destroyed(&mut self, e: Enemy, spawn_swarmers: bool) {
        let cur = self.current_player;
        self.award_points(cur, e.kind.points());
        self.audio.play_sfx(SfxKind::EnemyExplosion);
        self.spawn_burst(e.x + 4.0, e.y + 4.0, e.kind.scanner_color(), 10);

        // Release any abducted humanoid into Falling state
        if let Some(h_idx) = e.carrying_humanoid {
            if let Some(h) = self.players[cur].humanoids.get_mut(h_idx) {
                if h.state != HumanoidState::Dead {
                    h.state = HumanoidState::Falling {
                        start_y_i16: h.y.round() as i16,
                    };
                    h.vy = 0.2;
                }
            }
        }

        // Pods burst into 4 Swarmers!
        if spawn_swarmers && e.kind == EnemyKind::Pod {
            for k in 0..4 {
                let ang = (k as f32) * std::f32::consts::FRAC_PI_2 + 0.4;
                let id = self.alloc_enemy_id();
                self.players[cur].enemies.push(Enemy {
                    id,
                    kind: EnemyKind::Swarmer,
                    x: wrap_world_x(e.x + ang.cos() * 6.0),
                    y: (e.y + ang.sin() * 6.0).clamp(HUD_HEIGHT as f32 + 4.0, 236.0),
                    vx: ang.cos() * 2.2,
                    vy: ang.sin() * 1.8,
                    warp_timer: 0,
                    fire_timer: 40,
                    abduct_target: None,
                    carrying_humanoid: None,
                    phase: k as f32,
                });
            }
        }
    }

    fn step_humanoids(&mut self, allow_player_catch: bool) {
        let cur = self.current_player;
        let len = self.players[cur].humanoids.len();
        let mut planet_now_dead = false;

        for i in 0..len {
            let state = self.players[cur].humanoids[i].state;
            match state {
                HumanoidState::Dead => {}
                HumanoidState::Walking => {
                    let nx = wrap_world_x(
                        self.players[cur].humanoids[i].x + self.players[cur].humanoids[i].vx,
                    );
                    let ground_y = self.terrain_height_at(nx) - 8.0;
                    self.players[cur].humanoids[i].x = nx;
                    self.players[cur].humanoids[i].y = ground_y;
                }
                HumanoidState::Abducted(eid) => {
                    if let Some(e) = self.players[cur].enemies.iter().find(|e| e.id == eid) {
                        self.players[cur].humanoids[i].x = e.x + 3.0;
                        self.players[cur].humanoids[i].y = e.y + 8.0;
                    } else {
                        let sy = self.players[cur].humanoids[i].y.round() as i16;
                        self.players[cur].humanoids[i].state =
                            HumanoidState::Falling { start_y_i16: sy };
                        self.players[cur].humanoids[i].vy = 0.2;
                    }
                }
                HumanoidState::Falling { start_y_i16 } => {
                    let h = &mut self.players[cur].humanoids[i];
                    h.vy = (h.vy + 0.04).min(2.2);
                    h.y += h.vy;

                    if allow_player_catch && self.carrying_humanoid.is_none() {
                        let dx = shortest_world_dx(h.x, self.ship_x + 6.0);
                        if dx.abs() < 12.0 && (h.y - self.ship_y).abs() < 10.0 {
                            self.players[cur].humanoids[i].state = HumanoidState::CarriedByPlayer;
                            self.carrying_humanoid = Some(i);
                            self.award_points(cur, 500);
                            self.audio.play_sfx(SfxKind::HumanoidCatch);
                            self.popups.push(ScorePopup {
                                x: self.ship_x,
                                y: self.ship_y - 8.0,
                                sprite: SPR_SCORE_500,
                                timer: 45,
                            });
                            continue;
                        }
                    }

                    let hx = self.players[cur].humanoids[i].x;
                    let ground_y = self.terrain_height_at(hx) - 8.0;
                    if self.players[cur].humanoids[i].y >= ground_y {
                        let drop_dist = (ground_y as i16 - start_y_i16).max(0);
                        if drop_dist >= 52 || self.players[cur].planet_destroyed {
                            self.players[cur].humanoids[i].state = HumanoidState::Dead;
                            self.spawn_burst(hx, ground_y, [255, 100, 100], 8);
                            self.audio.play_sfx(SfxKind::EnemyExplosion);
                            if self.players[cur].alive_humanoids() == 0 {
                                planet_now_dead = true;
                            }
                        } else {
                            self.players[cur].humanoids[i].y = ground_y;
                            self.players[cur].humanoids[i].vy = 0.0;
                            self.players[cur].humanoids[i].state = HumanoidState::Walking;
                            self.award_points(cur, 250);
                            self.audio.play_sfx(SfxKind::HumanoidDrop);
                            self.popups.push(ScorePopup {
                                x: hx,
                                y: ground_y - 10.0,
                                sprite: SPR_SCORE_250,
                                timer: 40,
                            });
                        }
                    }
                }
                HumanoidState::CarriedByPlayer => {
                    let hx = wrap_world_x(self.ship_x + 5.0);
                    let hy = self.ship_y + 7.0;
                    self.players[cur].humanoids[i].x = hx;
                    self.players[cur].humanoids[i].y = hy;
                    let ground_y = self.terrain_height_at(hx) - 8.0;
                    if hy >= ground_y && !self.players[cur].planet_destroyed {
                        self.players[cur].humanoids[i].y = ground_y;
                        self.players[cur].humanoids[i].state = HumanoidState::Walking;
                        self.carrying_humanoid = None;
                        self.award_points(cur, 500);
                        self.audio.play_sfx(SfxKind::HumanoidDrop);
                        self.popups.push(ScorePopup {
                            x: hx,
                            y: ground_y - 10.0,
                            sprite: SPR_SCORE_500,
                            timer: 45,
                        });
                    }
                }
            }
        }

        if planet_now_dead && !self.players[cur].planet_destroyed {
            self.trigger_planet_explosion();
        }
    }

    fn trigger_planet_explosion(&mut self) {
        let cur = self.current_player;
        self.players[cur].planet_destroyed = true;
        self.flash_timer = 18;
        self.audio.play_sfx(SfxKind::PlanetExplosion);
        for e in &mut self.players[cur].enemies {
            if e.kind == EnemyKind::Lander {
                e.kind = EnemyKind::Mutant;
                e.carrying_humanoid = None;
                e.abduct_target = None;
            }
        }
    }

    fn step_enemies(&mut self, allow_fire: bool) {
        let cur = self.current_player;
        let ship_x = self.ship_x;
        let ship_y = self.ship_y;
        let planet_dead = self.players[cur].planet_destroyed;
        let mut planet_triggered = false;

        let count = self.players[cur].enemies.len();
        for i in 0..count {
            if self.players[cur].enemies[i].warp_timer > 0 {
                self.players[cur].enemies[i].warp_timer -= 1;
                continue;
            }

            let kind = self.players[cur].enemies[i].kind;
            match kind {
                EnemyKind::Lander => {
                    if let Some(h_idx) = self.players[cur].enemies[i].carrying_humanoid {
                        self.players[cur].enemies[i].vx = 0.0;
                        self.players[cur].enemies[i].vy = -0.65;
                        self.players[cur].enemies[i].y += -0.65;
                        if self.players[cur].enemies[i].y <= (HUD_HEIGHT + 4) as f32 {
                            // Humanoid consumed -> Lander becomes Mutant!
                            self.players[cur].humanoids[h_idx].state = HumanoidState::Dead;
                            self.players[cur].enemies[i].carrying_humanoid = None;
                            self.players[cur].enemies[i].kind = EnemyKind::Mutant;
                            self.audio.play_sfx(SfxKind::AbductAlert);
                            if self.players[cur].alive_humanoids() == 0 && !planet_dead {
                                planet_triggered = true;
                            }
                        }
                    } else {
                        // Look for nearby walking humanoid to abduct
                        let ex = self.players[cur].enemies[i].x;
                        let ey = self.players[cur].enemies[i].y;
                        let target = self.players[cur].enemies[i].abduct_target;
                        if target.is_none() && (self.next_rand() % 180) == 0 {
                            if let Some(hi) = self.players[cur].humanoids.iter().position(|h| {
                                h.state == HumanoidState::Walking
                                    && shortest_world_dx(h.x, ex).abs() < 180.0
                            }) {
                                self.players[cur].enemies[i].abduct_target = Some(hi);
                            }
                        }

                        if let Some(hi) = self.players[cur].enemies[i].abduct_target {
                            let h = &self.players[cur].humanoids[hi];
                            if h.state != HumanoidState::Walking {
                                self.players[cur].enemies[i].abduct_target = None;
                            } else {
                                let dx = shortest_world_dx(ex, h.x);
                                let dy = h.y - 8.0 - ey;
                                self.players[cur].enemies[i].vx = dx.signum() * 0.9;
                                self.players[cur].enemies[i].vy = dy.signum() * 0.85;
                                if dx.abs() < 6.0 && dy.abs() < 6.0 {
                                    let eid = self.players[cur].enemies[i].id;
                                    self.players[cur].humanoids[hi].state =
                                        HumanoidState::Abducted(eid);
                                    self.players[cur].enemies[i].carrying_humanoid = Some(hi);
                                    self.players[cur].enemies[i].abduct_target = None;
                                    self.audio.play_sfx(SfxKind::AbductAlert);
                                }
                            }
                        } else {
                            let desired_y =
                                (self.terrain_height_at(ex) - 42.0).clamp(44.0, 210.0);
                            self.players[cur].enemies[i].vy =
                                (desired_y - ey).clamp(-1.0, 1.0) * 0.45;
                        }

                        let vx = self.players[cur].enemies[i].vx;
                        let vy = self.players[cur].enemies[i].vy;
                        self.players[cur].enemies[i].x = wrap_world_x(ex + vx);
                        self.players[cur].enemies[i].y =
                            (ey + vy).clamp(HUD_HEIGHT as f32 + 4.0, 236.0);
                    }
                }
                EnemyKind::Mutant => {
                    let ex = self.players[cur].enemies[i].x;
                    let ey = self.players[cur].enemies[i].y;
                    let dx = shortest_world_dx(ex, ship_x);
                    let jitter = if (self.frame_count / 4) % 2 == 0 { 1.6 } else { -1.6 };
                    let vx = dx.signum() * 1.95;
                    let vy = (ship_y - ey).signum() * 1.2 + jitter;
                    self.players[cur].enemies[i].x = wrap_world_x(ex + vx);
                    self.players[cur].enemies[i].y =
                        (ey + vy).clamp(HUD_HEIGHT as f32 + 4.0, 238.0);
                }
                EnemyKind::Bomber => {
                    self.players[cur].enemies[i].phase += 0.04;
                    let ph = self.players[cur].enemies[i].phase;
                    let vx = self.players[cur].enemies[i].vx;
                    let ex = wrap_world_x(self.players[cur].enemies[i].x + vx);
                    let ey = (self.players[cur].enemies[i].y + ph.sin() * 0.9)
                        .clamp(HUD_HEIGHT as f32 + 6.0, 224.0);
                    self.players[cur].enemies[i].x = ex;
                    self.players[cur].enemies[i].y = ey;
                }
                EnemyKind::Pod => {
                    let vx = self.players[cur].enemies[i].vx;
                    let vy = self.players[cur].enemies[i].vy;
                    let ex = wrap_world_x(self.players[cur].enemies[i].x + vx);
                    let mut ey = self.players[cur].enemies[i].y + vy;
                    if ey < HUD_HEIGHT as f32 + 6.0 || ey > 224.0 {
                        self.players[cur].enemies[i].vy = -vy;
                        ey = ey.clamp(HUD_HEIGHT as f32 + 6.0, 224.0);
                    }
                    self.players[cur].enemies[i].x = ex;
                    self.players[cur].enemies[i].y = ey;
                }
                EnemyKind::Swarmer => {
                    let ex = self.players[cur].enemies[i].x;
                    let ey = self.players[cur].enemies[i].y;
                    self.players[cur].enemies[i].phase += 0.12;
                    let dx = shortest_world_dx(ex, ship_x);
                    let vx = dx.signum() * 2.25;
                    let vy = (ship_y - ey).signum() * 1.35
                        + self.players[cur].enemies[i].phase.sin() * 1.4;
                    self.players[cur].enemies[i].x = wrap_world_x(ex + vx);
                    self.players[cur].enemies[i].y =
                        (ey + vy).clamp(HUD_HEIGHT as f32 + 4.0, 240.0);
                }
                EnemyKind::Baiter => {
                    let ex = self.players[cur].enemies[i].x;
                    let ey = self.players[cur].enemies[i].y;
                    let dx = shortest_world_dx(ex, ship_x);
                    let dy = ship_y - ey;
                    self.players[cur].enemies[i].x = wrap_world_x(ex + dx.signum() * 3.1);
                    self.players[cur].enemies[i].y =
                        (ey + dy.signum() * 1.8).clamp(HUD_HEIGHT as f32 + 4.0, 240.0);
                }
            }

            if allow_fire {
                if self.players[cur].enemies[i].fire_timer > 0 {
                    self.players[cur].enemies[i].fire_timer -= 1;
                } else {
                    let ex = self.players[cur].enemies[i].x;
                    let ey = self.players[cur].enemies[i].y;
                    let dx = shortest_world_dx(ex, ship_x);
                    if kind == EnemyKind::Bomber {
                        self.shots.push(EnemyShot {
                            x: ex + 2.0,
                            y: ey + 2.0,
                            vx: 0.0,
                            vy: 0.0,
                            ttl: 240,
                            is_mine: true,
                        });
                        self.players[cur].enemies[i].fire_timer = 75;
                    } else if dx.abs() < 180.0 && kind != EnemyKind::Pod {
                        let dy = ship_y - ey;
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        let spd = if kind == EnemyKind::Baiter { 3.2 } else { 2.2 };
                        self.shots.push(EnemyShot {
                            x: ex + 4.0,
                            y: ey + 4.0,
                            vx: (dx / len) * spd,
                            vy: (dy / len) * spd,
                            ttl: 120,
                            is_mine: false,
                        });
                        self.players[cur].enemies[i].fire_timer = match kind {
                            EnemyKind::Mutant | EnemyKind::Baiter => 55,
                            _ => 110,
                        };
                    } else {
                        self.players[cur].enemies[i].fire_timer = 60;
                    }
                }
            }
        }

        if planet_triggered {
            self.trigger_planet_explosion();
        }
    }

    fn step_shots(&mut self) {
        for s in &mut self.shots {
            s.x = wrap_world_x(s.x + s.vx);
            s.y += s.vy;
            s.ttl = s.ttl.saturating_sub(1);
        }
        self.shots
            .retain(|s| s.ttl > 0 && s.y >= HUD_HEIGHT as f32 && s.y <= SCREEN_HEIGHT as f32);
    }

    fn check_player_death(&self) -> bool {
        let sx = self.ship_x + 7.0;
        let sy = self.ship_y + 3.0;
        for e in &self.cur_player().enemies {
            if e.warp_timer > 0 {
                continue;
            }
            if shortest_world_dx(sx, e.x + 5.0).abs() < 10.0 && (sy - (e.y + 4.0)).abs() < 6.5 {
                return true;
            }
        }
        for s in &self.shots {
            if shortest_world_dx(sx, s.x).abs() < 7.0 && (sy - s.y).abs() < 4.5 {
                return true;
            }
        }
        false
    }

    fn trigger_player_death(&mut self) {
        self.cur_player_mut().lives = self.cur_player().lives.saturating_sub(1);
        self.ship_thrusting = false;
        self.audio.set_thrust(false);
        self.audio.play_sfx(SfxKind::PlayerDeath);
        self.spawn_burst(self.ship_x + 8.0, self.ship_y + 3.0, [255, 220, 120], 24);
        if let Some(hi) = self.carrying_humanoid.take() {
            let cur = self.current_player;
            if let Some(h) = self.players[cur].humanoids.get_mut(hi) {
                h.state = HumanoidState::Falling {
                    start_y_i16: h.y.round() as i16,
                };
            }
        }
        self.mode = GameMode::PlayerDeath;
        self.state_timer = 90;
    }

    fn step_player_death(&mut self) {
        self.step_effects();
        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.state_timer == 0 {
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
            self.reset_ship_for_turn();
            self.mode = GameMode::PlayerBanner;
            self.state_timer = 65;
        }
    }

    fn step_wave_bonus(&mut self) {
        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.state_timer == 0 {
            let cur = self.current_player;
            let next_wave = self.players[cur].wave.saturating_add(1);
            self.init_player_wave(cur, next_wave, false);
            self.reset_ship_for_turn();
            self.mode = GameMode::Playing;
            self.audio.play_sfx(SfxKind::WarpIn);
        }
    }

    fn advance_after_player_out(&mut self) {
        if self.num_players == 2 {
            let other = 1 - self.current_player;
            if self.players[other].lives > 0 {
                self.current_player = other;
                self.reset_ship_for_turn();
                self.mode = GameMode::PlayerBanner;
                self.state_timer = 65;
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
        self.state_timer = 160;
    }

    fn step_high_score_entry(&mut self, inputs: GameInputs) {
        self.audio.set_thrust(false);
        let (_, _, left, right, _, fire_edge, bomb_edge, _) = self.active_controls(inputs);
        let confirm = fire_edge || bomb_edge || (inputs.start1 && !self.prev_inputs.start1);

        let Some(mut prompt) = self.hs_prompt.take() else {
            self.mode = GameMode::GameOver;
            self.state_timer = 160;
            return;
        };

        if prompt.repeat_cooldown > 0 {
            prompt.repeat_cooldown -= 1;
        }
        if (left || right) && prompt.repeat_cooldown == 0 {
            prompt.initials[prompt.cursor] =
                step_initial_char(prompt.initials[prompt.cursor], right);
            prompt.repeat_cooldown = 8;
        } else if !left && !right {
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
            self.init_player_wave(0, 1, true);
        }
    }

    fn step_effects(&mut self) {
        for p in &mut self.particles {
            p.x = wrap_world_x(p.x + p.vx);
            p.y += p.vy;
            p.ttl = p.ttl.saturating_sub(1);
        }
        self.particles.retain(|p| p.ttl > 0);

        for p in &mut self.popups {
            p.timer = p.timer.saturating_sub(1);
        }
        self.popups.retain(|p| p.timer > 0);
    }

    fn spawn_burst(&mut self, wx: f32, wy: f32, color: [u8; 3], count: usize) {
        for _ in 0..count {
            let ang = self.rand_range(0.0, std::f32::consts::TAU);
            let spd = self.rand_range(0.7, 3.0);
            let ttl = 20 + (self.next_rand() % 18) as u16;
            self.particles.push(Particle {
                x: wx,
                y: wy,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                color,
                ttl,
            });
        }
    }

    fn award_points(&mut self, player_idx: usize, pts: u32) {
        let p = &mut self.players[player_idx];
        p.score = (p.score + pts).min(9_999_990);
        while p.score >= p.next_extra_life {
            p.lives = p.lives.saturating_add(1);
            p.smart_bombs = p.smart_bombs.saturating_add(1);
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
    // Software 304x256 RGB Renderer + Live Scanner Minimap
    // -------------------------------------------------------------------------

    pub fn render(&mut self) {
        if self.flash_timer > 0 && self.flash_timer % 2 == 0 {
            for px in self.framebuffer.chunks_exact_mut(4) {
                px[0] = 65;
                px[1] = 20;
                px[2] = 65;
                px[3] = 255;
            }
        } else {
            self.framebuffer.fill(0);
            for px in self.framebuffer.chunks_exact_mut(4) {
                px[3] = 255;
            }
        }

        // 1. Stars
        let cam = self.camera_x;
        let stars = self.stars.clone();
        for s in &stars {
            let sx = world_to_screen_x(s.x, cam).round() as i32;
            if (0..SCREEN_WIDTH as i32).contains(&sx) {
                self.put_pixel(sx, s.y as i32, BASE_PALETTE[s.color_idx as usize]);
            }
        }

        // 2. Mountain Terrain
        if !self.cur_player().planet_destroyed {
            let mut prev_y = self.terrain_height_at(cam).round() as i32;
            for sx in 0..SCREEN_WIDTH {
                let wx = cam + sx as f32;
                let y = self.terrain_height_at(wx).round() as i32;
                let y0 = prev_y.min(y);
                let y1 = prev_y.max(y);
                for py in y0..=y1 {
                    self.put_pixel(sx as i32, py, BASE_PALETTE[7]);
                }
                prev_y = y;
            }
        }

        // 3. Humanoids
        let humanoids = self.cur_player().humanoids.clone();
        let h_frame = ((self.frame_count / 8) % 2) as usize;
        for h in &humanoids {
            if h.state == HumanoidState::Dead {
                continue;
            }
            let sx = world_to_screen_x(h.x, cam).round() as i32;
            if (-8..=(SCREEN_WIDTH as i32 + 8)).contains(&sx) {
                self.blit_sprite(sx, h.y.round() as i32, HUMANOID_FRAMES[h_frame]);
            }
        }

        // 4. Enemies
        let enemies = self.cur_player().enemies.clone();
        let l_frame = ((self.frame_count / 6) % 3) as usize;
        let b_frame = ((self.frame_count / 5) % 4) as usize;
        let p_frame = ((self.frame_count / 8) % 2) as usize;
        for e in &enemies {
            let sx = world_to_screen_x(e.x, cam).round() as i32;
            if !(-16..=(SCREEN_WIDTH as i32 + 16)).contains(&sx) {
                continue;
            }
            let sy = e.y.round() as i32;
            if e.warp_timer > 0 {
                let r = e.warp_timer as i32;
                let c = e.kind.scanner_color();
                self.put_pixel(sx + 4 - r, sy + 4, c);
                self.put_pixel(sx + 4 + r, sy + 4, c);
                self.put_pixel(sx + 4, sy + 4 - r / 2, c);
                self.put_pixel(sx + 4, sy + 4 + r / 2, c);
                continue;
            }
            let spr = match e.kind {
                EnemyKind::Lander => LANDER_FRAMES[l_frame],
                EnemyKind::Mutant => SPR_MUTANT,
                EnemyKind::Bomber => BOMBER_FRAMES[b_frame],
                EnemyKind::Pod => POD_FRAMES[p_frame],
                EnemyKind::Swarmer => SPR_SWARMER,
                EnemyKind::Baiter => BAITER_FRAMES[l_frame],
            };
            self.blit_sprite(sx, sy, spr);
        }

        // 5. Lasers & Enemy Shots
        let lasers = self.lasers.clone();
        for l in &lasers {
            let sx = world_to_screen_x(l.x, cam).round() as i32;
            let sy = l.y.round() as i32;
            let c1 = BASE_PALETTE[10 + ((self.frame_count as usize) % 6)];
            let c2 = BASE_PALETTE[9];
            for k in 0..42 {
                let px = sx + (l.dir as i32) * k;
                if (0..SCREEN_WIDTH as i32).contains(&px) {
                    let col = if (k / 6 + self.frame_count as i32) % 2 == 0 {
                        c1
                    } else {
                        c2
                    };
                    self.put_pixel(px, sy, col);
                }
            }
        }

        let shots = self.shots.clone();
        let m_frame = ((self.frame_count / 6) % 2) as usize;
        for s in &shots {
            let sx = world_to_screen_x(s.x, cam).round() as i32;
            let sy = s.y.round() as i32;
            if !(-4..=(SCREEN_WIDTH as i32 + 4)).contains(&sx) {
                continue;
            }
            if s.is_mine {
                self.blit_sprite(sx - 2, sy - 1, MINE_FRAMES[m_frame]);
            } else {
                self.put_pixel(sx, sy, [255, 255, 255]);
                self.put_pixel(sx + 1, sy, [255, 255, 100]);
            }
        }

        // 6. Player Defender Ship
        if matches!(
            self.mode,
            GameMode::Playing | GameMode::PlayerBanner | GameMode::WaveBonus
        ) {
            let sx = world_to_screen_x(self.ship_x, cam).round() as i32;
            let sy = self.ship_y.round() as i32;
            let spr = if self.ship_facing >= 0.0 {
                SPR_SHIP_RIGHT
            } else {
                SPR_SHIP_LEFT
            };
            self.blit_sprite(sx, sy, spr);
        }

        // 7. Particles & Score Popups
        let particles = self.particles.clone();
        for p in &particles {
            let sx = world_to_screen_x(p.x, cam).round() as i32;
            if (0..SCREEN_WIDTH as i32).contains(&sx) {
                self.put_pixel(sx, p.y.round() as i32, p.color);
            }
        }
        let popups = self.popups.clone();
        for pop in &popups {
            let sx = world_to_screen_x(pop.x, cam).round() as i32;
            if (-12..=(SCREEN_WIDTH as i32 + 12)).contains(&sx) {
                self.blit_sprite(sx, pop.y.round() as i32, pop.sprite);
            }
        }

        // 8. Top HUD + Live Scanner
        self.render_hud();

        // 9. Screen Overlays
        match self.mode {
            GameMode::Attract => self.render_attract(),
            GameMode::PlayerBanner => {
                let msg = format!("PLAYER {}", self.current_player + 1);
                self.draw_text_centered(116, &msg, [0, 235, 255]);
            }
            GameMode::WaveBonus => {
                let w = self.cur_player().wave;
                let alive = self.cur_player().alive_humanoids();
                let per_h = 100 * (w as usize).min(5);
                self.draw_text_centered(72, &format!("ATTACK WAVE {w} COMPLETED"), [0, 235, 255]);
                self.draw_text_centered(
                    94,
                    &format!("BONUS X {per_h} = {}", alive * per_h),
                    [255, 190, 0],
                );
                let total_w = alive * 10;
                let start_x = (SCREEN_WIDTH.saturating_sub(total_w)) / 2;
                for i in 0..alive {
                    self.blit_sprite((start_x + i * 10) as i32, 118, SPR_LIFE_ICON);
                    self.blit_sprite((start_x + i * 10 + 3) as i32, 128, HUMANOID_FRAMES[0]);
                }
            }
            GameMode::HighScoreEntry => {
                if let Some(prompt) = self.hs_prompt.clone() {
                    self.draw_text_centered(64, "HALL OF FAME", [255, 220, 40]);
                    self.draw_text_centered(
                        82,
                        &format!("PLAYER {} ENTER INITIALS", prompt.player_idx + 1),
                        [0, 235, 255],
                    );
                    let mut chars = prompt.initials;
                    if (self.frame_count / 10) % 2 == 1 {
                        chars[prompt.cursor] = '-';
                    }
                    let s: String = chars.iter().collect();
                    self.draw_text_centered(112, &s, [255, 255, 255]);
                }
            }
            GameMode::GameOver => {
                if self.num_players == 2 {
                    self.draw_text_centered(
                        98,
                        &format!("PLAYER {}", self.current_player + 1),
                        [0, 235, 255],
                    );
                }
                self.draw_text_centered(118, "GAME OVER", [255, 60, 60]);
            }
            _ => {}
        }
    }

    fn render_hud(&mut self) {
        // Clear top HUD band
        for y in 0..HUD_HEIGHT {
            for x in 0..SCREEN_WIDTH {
                let off = (y * SCREEN_WIDTH + x) * 4;
                self.framebuffer[off] = 0;
                self.framebuffer[off + 1] = 0;
                self.framebuffer[off + 2] = 0;
                self.framebuffer[off + 3] = 255;
            }
        }
        // Classic Williams blue separator line & scanner frame
        let blue = [55, 75, 235];
        for x in 0..SCREEN_WIDTH as i32 {
            self.put_pixel(x, 31, blue);
        }
        for y in 0..31 {
            self.put_pixel(84, y, blue);
            self.put_pixel(220, y, blue);
        }

        // Left: Lives, Smart Bombs, Score
        let (lives_raw, bombs_raw, score, wave) = {
            let p = self.cur_player();
            (p.lives, p.smart_bombs, p.score, p.wave)
        };
        if !matches!(self.mode, GameMode::Attract) {
            let lives = lives_raw.saturating_sub(1).min(5);
            for i in 0..lives {
                self.blit_sprite(6 + i as i32 * 12, 4, SPR_LIFE_ICON);
            }
            let bombs = bombs_raw.min(5);
            for i in 0..bombs {
                self.blit_sprite(6 + i as i32 * 9, 11, SPR_SMART_BOMB);
            }
        }
        let sc_str = format!("{:>7}", score);
        self.draw_text(6, 20, &sc_str, [80, 140, 255]);

        // Right: Wave & High Score
        if !matches!(self.mode, GameMode::Attract) {
            let wave_str = format!("W{:02}", wave);
            self.draw_text(226, 4, &wave_str, [0, 230, 180]);
        }
        let hi_str = format!("{:>7}", self.high_score);
        self.draw_text(226, 20, &hi_str, [255, 190, 40]);

        // Center Scanner (85..219, width 134 px representing WORLD_WIDTH 2432 px centered on ship!)
        let center_wx = if matches!(self.mode, GameMode::Attract) {
            wrap_world_x(self.camera_x + SCREEN_WIDTH as f32 * 0.5)
        } else {
            self.ship_x
        };
        let scan_w = 134.0f32;
        let to_scan_x = |wx: f32| -> i32 {
            let dx = shortest_world_dx(center_wx, wx);
            let norm = dx / WORLD_WIDTH; // -0.5..+0.5
            (152.0 + norm * scan_w).round() as i32
        };

        // Viewport brackets in scanner
        for dy in [1, 2, 28, 29] {
            self.put_pixel(152 - 9, dy, [200, 200, 220]);
            self.put_pixel(152 + 9, dy, [200, 200, 220]);
        }

        // Scanner terrain dots
        if !self.cur_player().planet_destroyed {
            for i in (0..self.terrain.len()).step_by(3) {
                let wx = i as f32 * 8.0;
                let sx = to_scan_x(wx);
                let sy = (4.0 + (self.terrain[i] - 32.0) / 224.0 * 25.0).round() as i32;
                self.put_pixel(sx, sy.clamp(2, 29), [160, 70, 0]);
            }
        }

        // Scanner humanoids
        let humanoids = self.cur_player().humanoids.clone();
        for h in &humanoids {
            if h.state == HumanoidState::Dead {
                continue;
            }
            let sx = to_scan_x(h.x);
            let sy = (4.0 + (h.y - 32.0) / 224.0 * 25.0).round() as i32;
            self.put_pixel(sx, sy.clamp(2, 29), [255, 110, 220]);
        }

        // Scanner enemies
        let enemies = self.cur_player().enemies.clone();
        for e in &enemies {
            let sx = to_scan_x(e.x);
            let sy = (4.0 + (e.y - 32.0) / 224.0 * 25.0).round() as i32;
            let c = e.kind.scanner_color();
            self.put_pixel(sx, sy.clamp(2, 29), c);
            self.put_pixel(sx + 1, sy.clamp(2, 29), c);
        }

        // Scanner player blip
        if !matches!(self.mode, GameMode::Attract) {
            let sy = (4.0 + (self.ship_y - 32.0) / 224.0 * 25.0).round() as i32;
            self.put_pixel(152, sy.clamp(2, 29), [255, 255, 255]);
            self.put_pixel(153, sy.clamp(2, 29), [255, 255, 255]);
            self.put_pixel(152, (sy + 1).clamp(2, 29), [255, 255, 255]);
        }
    }

    fn render_attract(&mut self) {
        self.draw_text_centered(42, "DEFENDER", [255, 80, 255]);

        let show_hof = !self.high_scores.is_empty() && ((self.frame_count / 300) % 2 == 1);
        if show_hof {
            self.draw_text_centered(62, "TODAYS GREATEST", [255, 210, 40]);
            let entries = self.high_scores.clone();
            for (i, e) in entries.iter().enumerate() {
                let ini: String = e.initials.iter().collect();
                let line = format!("{}  {}  {:>6}", i + 1, ini, e.score);
                self.draw_text_centered(80 + i * 11, &line, [0, 235, 255]);
            }
        } else {
            self.blit_sprite(92, 66, LANDER_FRAMES[0]);
            self.draw_text(112, 67, "LANDER  150", [0, 210, 0]);
            self.blit_sprite(92, 81, SPR_MUTANT);
            self.draw_text(112, 82, "MUTANT  150", [210, 80, 255]);
            self.blit_sprite(92, 96, BAITER_FRAMES[0]);
            self.draw_text(112, 97, "BAITER  200", [255, 220, 40]);
            self.blit_sprite(92, 111, BOMBER_FRAMES[0]);
            self.draw_text(112, 112, "BOMBER  250", [80, 140, 255]);
            self.blit_sprite(92, 126, POD_FRAMES[0]);
            self.draw_text(112, 127, "POD    1000", [0, 240, 255]);
            self.blit_sprite(93, 142, SPR_SWARMER);
            self.draw_text(112, 141, "SWARMER 150", [255, 60, 60]);
        }

        let coin_str = if self.free_play {
            "FREE PLAY"
        } else {
            "1 COIN 1 PLAY"
        };
        self.draw_text_centered(165, coin_str, [255, 220, 60]);
        if (self.frame_count / 24) % 2 == 0 {
            self.draw_text_centered(181, "PRESS START", [255, 255, 255]);
        }
    }

    #[inline]
    fn put_pixel(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x < 0 || y < 0 || x >= SCREEN_WIDTH as i32 || y >= SCREEN_HEIGHT as i32 {
            return;
        }
        let off = (y as usize * SCREEN_WIDTH + x as usize) * 4;
        self.framebuffer[off] = rgb[0];
        self.framebuffer[off + 1] = rgb[1];
        self.framebuffer[off + 2] = rgb[2];
        self.framebuffer[off + 3] = 255;
    }

    fn blit_sprite(&mut self, x: i32, y: i32, spr: Sprite4) {
        for r in 0..spr.h {
            let py = y + r as i32;
            if py < 0 || py >= SCREEN_HEIGHT as i32 {
                continue;
            }
            for c in 0..spr.w {
                let idx = spr.pixels[r * spr.w + c];
                if idx == 0 {
                    continue;
                }
                let px = x + c as i32;
                if px < 0 || px >= SCREEN_WIDTH as i32 {
                    continue;
                }
                self.put_pixel(px, py, BASE_PALETTE[idx as usize]);
            }
        }
    }

    pub fn draw_text(&mut self, x: usize, y: usize, text: &str, rgb: [u8; 3]) {
        for (i, ch) in text.chars().enumerate() {
            let gx = x + i * 6;
            if gx >= SCREEN_WIDTH {
                break;
            }
            let glyph = glyph_5x7(ch);
            for (r, &bits) in glyph.iter().enumerate() {
                for c in 0..5 {
                    if (bits & (0x80 >> c)) != 0 {
                        self.put_pixel((gx + c) as i32, (y + r) as i32, rgb);
                    }
                }
            }
        }
    }

    pub fn draw_text_centered(&mut self, y: usize, text: &str, rgb: [u8; 3]) {
        let w = text.chars().count() * 6;
        let x = SCREEN_WIDTH.saturating_sub(w) / 2;
        self.draw_text(x, y, text, rgb);
    }
}

#[inline]
pub fn wrap_world_x(x: f32) -> f32 {
    x.rem_euclid(WORLD_WIDTH)
}

#[inline]
pub fn shortest_world_dx(from_x: f32, to_x: f32) -> f32 {
    let mut dx = to_x - from_x;
    if dx > WORLD_WIDTH * 0.5 {
        dx -= WORLD_WIDTH;
    } else if dx < -WORLD_WIDTH * 0.5 {
        dx += WORLD_WIDTH;
    }
    dx
}

#[inline]
pub fn world_to_screen_x(world_x: f32, camera_x: f32) -> f32 {
    let mut dx = world_x - camera_x;
    if dx > WORLD_WIDTH * 0.5 {
        dx -= WORLD_WIDTH;
    } else if dx < -WORLD_WIDTH * 0.5 {
        dx += WORLD_WIDTH;
    }
    dx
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
