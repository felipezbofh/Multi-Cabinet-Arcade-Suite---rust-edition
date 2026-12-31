//! Native Rust clone of the Defender arcade simulation.
//!
//! Physics, timing and difficulty follow measurements of the original machine:
//! coordinates are the arcade's 304x256 bitmap space (of which 292x240 is visible),
//! the planet is 2048 pixels around, and one `step_frame` is one 60.1 Hz video frame.
//! Rendering lives in `render.rs`.

use super::assets::{Sprite4, SPR_HUMANOID_0, SPR_SCORE_250, SPR_SCORE_500};
use super::audio::{DefenderAudio, SfxKind};

/// Visible picture size.
pub const SCREEN_WIDTH: usize = 292;
pub const SCREEN_HEIGHT: usize = 240;
/// Bitmap coordinate of the first visible pixel.
pub const VIEW_X: i32 = 12;
pub const VIEW_Y: i32 = 7;
/// Bitmap row where the playfield starts (below the scanner line).
pub const PLAYFIELD_TOP: f32 = 42.0;
const PLAYFIELD_BOTTOM: f32 = 240.0;
const FIELD_WIDTH: f32 = 304.0;
pub const WORLD_WIDTH: f32 = 2048.0;

const EXTRA_LIFE_STEP: u32 = 10_000;
const START_LIVES: u8 = 3;
const START_BOMBS: u8 = 3;
const MAX_LASERS: usize = 4;

// Ship motion (pixels per frame): thrust 768/8192, drag 1/64 => 6 px/frame flat out.
const SHIP_THRUST: f32 = 768.0 / 8192.0;
const SHIP_DRAG: f32 = 1.0 - 1.0 / 64.0;
const SHIP_VERT_START: f32 = 1.0;
const SHIP_VERT_ACCEL: f32 = 8.0 / 256.0;
const SHIP_VERT_MAX: f32 = 2.0;
const SHIP_MIN_Y: f32 = 42.0;
const SHIP_MAX_Y: f32 = 238.0;
/// Resting screen column when facing right / left, and how far speed pushes it inward.
const SHIP_COL_RIGHT: f32 = 64.0;
const SHIP_COL_LEFT: f32 = 224.0;
const SHIP_COL_PER_SPEED: f32 = 8.0;

const LASER_SPEED: f32 = 8.0;
const LASER_TAIL_SPEED: f32 = 2.0;
const FALL_GRAVITY: f32 = 2.0 / 256.0;
const SAFE_LANDING_SPEED: f32 = 0.65;
/// Frames an enemy takes to assemble itself, and an explosion to disperse.
pub const APPEAR_FRAMES: u16 = 44;
pub const BURST_FRAMES: u16 = 44;
const DEATH_FLASH_FRAMES: u16 = 38;
const DEATH_FRAMES: u16 = 145;
const TURN_START_FRAMES: u16 = 120;
const HYPERSPACE_FRAMES: u16 = 28;
const WAVE_BONUS_FRAMES: u16 = 170;

/// Per-wave difficulty, in pixels (or frames) per frame.
#[derive(Clone, Copy, Debug)]
pub struct WaveParams {
    pub landers: u8,
    pub bombers: u8,
    pub pods: u8,
    pub batch_frames: u16,
    pub lander_vx: f32,
    pub lander_vy: f32,
    pub lander_shot: u16,
    pub bomber_vx: f32,
    pub mutant_vx: f32,
    pub mutant_vy: f32,
    pub mutant_shot: u16,
    pub swarmer_vx: f32,
    pub swarmer_shot: u16,
    pub baiter_frames: u16,
}

impl WaveParams {
    /// Difficulty of `wave`, after `batches` reinforcement groups have arrived.
    pub fn for_wave(wave: u16, batches: u8) -> Self {
        let i = (wave.max(1) as usize - 1).min(4);
        let pick = |t: [f32; 5]| t[i];
        let b = f32::from(batches.min(3));
        Self {
            landers: if wave <= 1 { 15 } else { 20 },
            bombers: [0, 3, 4, 5, 5][i],
            pods: [0, 1, 3, 4, 5][i],
            batch_frames: pick([450.0, 375.0, 300.0, 240.0, 240.0]) as u16,
            lander_vx: pick([1.0, 1.25, 1.5, 1.75, 1.81]) + 0.09 * b,
            lander_vy: pick([0.44, 0.69, 1.0, 1.0, 1.0]) + 0.06 * b,
            lander_shot: (pick([64.0, 48.0, 32.0, 32.0, 30.0]) - 4.0 * b).max(16.0) as u16,
            bomber_vx: pick([1.0, 1.25, 1.375, 1.5, 1.5]),
            mutant_vx: pick([1.0, 1.5, 1.75, 1.875, 2.0]) + 0.25 * b,
            mutant_vy: pick([0.5, 0.99, 1.125, 1.19, 1.21]) + 0.03 * b,
            mutant_shot: (pick([32.0, 24.0, 20.0, 18.0, 16.0]) - 2.0 * b).max(8.0) as u16,
            swarmer_vx: pick([1.0, 1.25, 1.31, 1.375, 1.44]) + 0.25 * b,
            swarmer_shot: (pick([31.0, 31.0, 31.0, 28.0, 26.0]) - 2.0 * b) as u16,
            baiter_frames: (pick([192.0, 176.0, 144.0, 128.0, 124.0]) - 12.0 * b) as u16 * 15,
        }
    }
}

const DEFAULT_HALL_OF_FAME: [(u32, &str); 8] = [
    (21_270, "DRJ"),
    (18_315, "SAM"),
    (15_920, "LED"),
    (14_285, "PGD"),
    (12_520, "CRB"),
    (11_035, "MRS"),
    (8_265, "SSR"),
    (6_010, "TMH"),
];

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
    /// How far below the ridge line this one likes to stand.
    pub depth: f32,
}

/// A beam in screen space: a fast bright head dragging a slowly dissolving trail.
#[derive(Clone, Debug)]
pub struct LaserBeam {
    pub head: f32,
    pub tail: f32,
    pub y: f32,
    pub dir: f32, // +1.0 or -1.0
}

/// A sprite flying apart into (or assembling itself from) a grid of 2x2 fragments.
#[derive(Clone, Debug)]
pub struct SpriteBurst {
    pub x: f32,
    pub y: f32,
    pub sprite: Sprite4,
    pub age: u16,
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

/// One spark of the player's death explosion.
#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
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
    pub batches: u8,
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
            baiter_timer: 2880,
            batches: 0,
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
pub(crate) struct Star {
    pub x: f32,
    pub y: f32,
    pub color: u8,
    pub lit: bool,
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
    pub ship_vy: f32,
    pub ship_facing: f32, // +1.0 right, -1.0 left
    pub ship_thrusting: bool,
    pub camera_x: f32,
    /// Ship column in bitmap coordinates.
    pub camera_lead: f32,
    pub carrying_humanoid: Option<usize>,

    pub lasers: Vec<LaserBeam>,
    pub shots: Vec<EnemyShot>,
    pub particles: Vec<Particle>,
    pub popups: Vec<ScorePopup>,
    pub bursts: Vec<SpriteBurst>,
    pub hs_prompt: Option<HighScorePrompt>,

    pub flash_timer: u16,
    pub state_timer: u16,
    pub frame_count: u64,
    /// Frames since attract mode (re)started.
    pub attract_frame: u32,
    /// Remaining frames of an off-screen hyperspace jump.
    pub hyper_timer: u16,
    /// Remaining frames of the planet's destruction.
    pub planet_timer: u16,
    pub bonus_shown: usize,
    pub bonus_total: usize,
    next_enemy_id: u32,

    pub(crate) terrain: Vec<f32>,
    pub(crate) stars: Vec<Star>,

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
            ship_x: SHIP_COL_RIGHT,
            ship_y: 128.0,
            ship_vx: 0.0,
            ship_vy: 0.0,
            ship_facing: 1.0,
            ship_thrusting: false,
            camera_x: 0.0,
            camera_lead: SHIP_COL_RIGHT,
            carrying_humanoid: None,
            lasers: Vec::new(),
            shots: Vec::new(),
            particles: Vec::new(),
            popups: Vec::new(),
            bursts: Vec::new(),
            hs_prompt: None,
            flash_timer: 0,
            state_timer: 0,
            frame_count: 0,
            attract_frame: 0,
            hyper_timer: 0,
            planet_timer: 0,
            bonus_shown: 0,
            bonus_total: 0,
            next_enemy_id: 1,
            terrain: Vec::new(),
            stars: Vec::new(),
            framebuffer: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            audio: DefenderAudio::new(),
            audio_samples: Vec::new(),
            rng_state: 0xDEFE_1980,
            prev_inputs: GameInputs::default(),
        };
        game.high_scores = Self::default_scores();
        game.high_score = game.high_scores[0].score;
        game.generate_terrain_and_stars();
        game.init_player_wave(0, 1, true);
        game.render();
        game
    }

    fn default_scores() -> Vec<HighScoreEntry> {
        DEFAULT_HALL_OF_FAME
            .iter()
            .map(|&(score, name)| {
                let mut initials = [' '; 3];
                for (slot, ch) in initials.iter_mut().zip(name.chars()) {
                    *slot = ch;
                }
                HighScoreEntry { score, initials }
            })
            .collect()
    }

    pub fn reset(&mut self) {
        self.num_players = 1;
        self.current_player = 0;
        self.players = [PlayerState::new(), PlayerState::new()];
        self.hs_prompt = None;
        self.flash_timer = 0;
        self.audio.stop_all();
        self.init_player_wave(0, 1, true);
        self.reset_ship_for_turn();
        self.enter_attract();
        self.render();
    }

    fn enter_attract(&mut self) {
        self.mode = GameMode::Attract;
        self.attract_frame = 0;
        self.flash_timer = 0;
        self.planet_timer = 0;
        self.audio.stop_all();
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

    /// Builds an original ridge line in the arcade's style: every pixel column steps
    /// the line exactly one pixel up or down, so slopes are 45 degrees and "flat"
    /// ground is a one-pixel zigzag.
    fn generate_terrain_and_stars(&mut self) {
        let n = WORLD_WIDTH as usize;
        let (top, base) = (160.0f32, 225.0f32);
        let mut steps: Vec<f32> = Vec::with_capacity(n);
        let run = |steps: &mut Vec<f32>, len: usize, dir: i32| {
            for _ in 0..len {
                let flat = if steps.len() % 2 == 0 { 1.0 } else { -1.0 };
                steps.push(if dir == 0 { flat } else { dir as f32 });
            }
        };
        // Opening view: a plain, one large peak and two foothills.
        run(&mut steps, 126, 0);
        for (len, dir) in [(32, -1), (32, 1), (20, 0), (13, -1), (13, 1), (60, 0)] {
            run(&mut steps, len, dir);
        }
        // The rest of the planet: hills of varied height, plateaus and plains.
        while steps.len() < n - 220 {
            // Now and then a broad massif climbs far above the other hills.
            if self.next_rand() % 6 == 0 {
                for dir in [-1, 1] {
                    for _ in 0..5 {
                        run(&mut steps, 12, dir);
                        run(&mut steps, 2 * (1 + self.next_rand() % 5) as usize, 0);
                    }
                }
                continue;
            }
            let height = 4 + (self.next_rand() % 26) as usize;
            let plateau = if self.next_rand() % 3 == 0 {
                2 * (4 + self.next_rand() % 14) as usize
            } else {
                0
            };
            let broken = self.next_rand() % 3 == 0;
            for dir in [-1, 1] {
                if broken {
                    let half = height / 2;
                    run(&mut steps, half, dir);
                    run(&mut steps, 8, 0);
                    run(&mut steps, height - half, dir);
                } else {
                    run(&mut steps, height, dir);
                }
                if dir == -1 {
                    run(&mut steps, plateau, 0);
                }
            }
            let gap = match self.next_rand() % 4 {
                0 => 60,
                1 => 24,
                _ => 0,
            };
            run(&mut steps, gap, 0);
        }
        while steps.len() < n {
            run(&mut steps, 1, 0);
        }
        let mut h = base;
        self.terrain = steps
            .iter()
            .take(n)
            .map(|d| {
                h = (h + d).clamp(top, base + 8.0);
                h
            })
            .collect();

        self.stars.clear();
        for _ in 0..16 {
            let x = self.rand_range(0.0, FIELD_WIDTH);
            let y = self.rand_range(PLAYFIELD_TOP + 2.0, 176.0);
            let color = (self.next_rand() % 6) as u8;
            self.stars.push(Star { x, y, color, lit: true });
        }
    }

    pub fn terrain_height_at(&self, world_x: f32) -> f32 {
        if self.cur_player().planet_destroyed {
            return PLAYFIELD_BOTTOM - 4.0;
        }
        self.terrain[wrap_world_x(world_x) as usize % self.terrain.len()]
    }

    fn alloc_enemy_id(&mut self) -> u32 {
        let id = self.next_enemy_id;
        self.next_enemy_id = self.next_enemy_id.wrapping_add(1).max(1);
        id
    }

    fn init_player_wave(&mut self, player_idx: usize, wave: u16, reset_humanoids: bool) {
        self.players[player_idx].wave = wave;
        // Every fifth wave restores the planet and all ten humanoids.
        if reset_humanoids || wave % 5 == 0 {
            let mut list = Vec::with_capacity(10);
            for i in 0..10 {
                let x = self.rand_range(0.0, WORLD_WIDTH);
                let depth = self.rand_range(0.0, 14.0);
                list.push(Humanoid {
                    x,
                    y: (self.terrain[x as usize % self.terrain.len()] + depth).min(231.0),
                    vx: if i % 2 == 0 { 0.06 } else { -0.06 },
                    vy: 0.0,
                    state: HumanoidState::Walking,
                    depth,
                });
            }
            self.players[player_idx].humanoids = list;
            self.players[player_idx].planet_destroyed = false;
        }

        let params = WaveParams::for_wave(wave, 0);
        let p = &mut self.players[player_idx];
        p.enemies.clear();
        p.wave_timer = 0;
        p.batches = 0;
        p.baiter_timer = params.baiter_frames;
        p.pending_landers = params.landers;
        p.spawn_timer = params.batch_frames;

        self.spawn_lander_batch(player_idx);
        for k in 0..params.bombers {
            // Bombers patrol in tight squadrons.
            let base = 0.55 * WORLD_WIDTH + f32::from(k / 3) * 700.0;
            let x = base + self.rand_range(0.0, 60.0);
            let y = self.rand_range(80.0, 170.0);
            let dir = if k / 3 % 2 == 0 { 1.0 } else { -1.0 };
            self.spawn_enemy(player_idx, EnemyKind::Bomber, x, y, dir * params.bomber_vx, 0.0);
        }
        for _ in 0..params.pods {
            let x = 0.5 * WORLD_WIDTH + self.rand_range(-500.0, 500.0);
            let y = self.rand_range(60.0, 200.0);
            let vx = self.rand_range(-0.9, 0.9);
            let vy = self.rand_range(-0.25, 0.25);
            self.spawn_enemy(player_idx, EnemyKind::Pod, x, y, vx, vy);
        }
    }

    fn spawn_enemy(&mut self, idx: usize, kind: EnemyKind, x: f32, y: f32, vx: f32, vy: f32) {
        let id = self.alloc_enemy_id();
        let phase = self.rand_range(0.0, 1.0);
        let fire_timer = 40 + (self.next_rand() % 90) as u16;
        self.players[idx].enemies.push(Enemy {
            id,
            kind,
            x: wrap_world_x(x),
            y,
            vx,
            vy,
            warp_timer: APPEAR_FRAMES,
            fire_timer,
            abduct_target: None,
            carrying_humanoid: None,
            phase,
        });
    }

    /// Up to five landers materialize together along the top of the playfield.
    fn spawn_lander_batch(&mut self, idx: usize) {
        let params = WaveParams::for_wave(self.players[idx].wave, self.players[idx].batches);
        let count = self.players[idx].pending_landers.min(5);
        self.players[idx].pending_landers -= count;
        for _ in 0..count {
            let x = self.rand_range(0.0, WORLD_WIDTH);
            let dir = if self.next_rand() & 1 == 0 { 1.0 } else { -1.0 };
            let vx = dir * params.lander_vx * self.rand_range(0.65, 1.0);
            let kind = if self.players[idx].planet_destroyed {
                EnemyKind::Mutant
            } else {
                EnemyKind::Lander
            };
            let y = 44.0 + self.rand_range(0.0, 3.0);
            self.spawn_enemy(idx, kind, x, y, vx, params.lander_vy);
        }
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
        self.planet_timer = 0;
        self.audio.stop_all();
        self.audio.play_sfx(SfxKind::GameStart);
        self.mode = GameMode::PlayerBanner;
        self.state_timer = TURN_START_FRAMES;
        true
    }

    fn reset_ship_for_turn(&mut self) {
        self.ship_x = SHIP_COL_RIGHT;
        self.ship_y = 128.0;
        self.ship_vx = 0.0;
        self.ship_vy = 0.0;
        self.ship_facing = 1.0;
        self.ship_thrusting = false;
        self.camera_lead = SHIP_COL_RIGHT;
        self.camera_x = 0.0;
        self.hyper_timer = 0;
        self.carrying_humanoid = None;
        self.lasers.clear();
        self.shots.clear();
        self.particles.clear();
        self.popups.clear();
        self.bursts.clear();
    }

    fn params(&self) -> WaveParams {
        let p = self.cur_player();
        WaveParams::for_wave(p.wave, p.batches)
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

    /// Attract mode is a silent scripted loop; `render.rs` draws it from this clock.
    fn step_attract(&mut self) {
        self.audio.set_thrust(false);
        self.attract_frame = (self.attract_frame + 1) % super::render::ATTRACT_LOOP;
    }

    fn step_player_banner(&mut self) {
        self.audio.set_thrust(false);
        self.step_stars(0.0);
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

        if self.planet_timer > 0 {
            self.step_planet_destruction();
        }

        if self.hyper_timer > 0 {
            // Mid-jump: the world keeps running but there is no ship in it.
            self.hyper_timer -= 1;
            if self.hyper_timer == 0 {
                self.audio.play_sfx(SfxKind::WarpIn);
                if self.next_rand() % 4 == 0 {
                    self.trigger_player_death();
                    return;
                }
            }
            self.step_world();
            return;
        }

        if rev_edge {
            self.ship_facing = -self.ship_facing;
        }

        // Horizontal thrust and drag.
        self.ship_thrusting = false;
        self.ship_vx *= SHIP_DRAG;
        if left != right {
            self.ship_facing = if right { 1.0 } else { -1.0 };
            self.ship_vx += self.ship_facing * SHIP_THRUST;
            self.ship_thrusting = true;
        }
        self.ship_x = wrap_world_x(self.ship_x + self.ship_vx);
        self.audio.set_thrust(self.ship_thrusting);

        // Vertical: an instant 1 px/frame kick that builds to 2, and stops dead.
        let want = f32::from(down as i8 - up as i8);
        if want == 0.0 {
            self.ship_vy = 0.0;
        } else if self.ship_vy * want <= 0.0 {
            self.ship_vy = want * SHIP_VERT_START;
        } else {
            self.ship_vy = want * (self.ship_vy.abs() + SHIP_VERT_ACCEL).min(SHIP_VERT_MAX);
        }
        self.ship_y = (self.ship_y + self.ship_vy).clamp(SHIP_MIN_Y, SHIP_MAX_Y);

        // The view slides two pixels a frame toward where the ship belongs on screen.
        let ahead = (self.ship_vx * self.ship_facing).max(0.0) * SHIP_COL_PER_SPEED;
        let target = if self.ship_facing > 0.0 {
            SHIP_COL_RIGHT + ahead
        } else {
            SHIP_COL_LEFT - ahead
        };
        self.camera_lead += (target - self.camera_lead).clamp(-2.0, 2.0);
        let old_camera = self.camera_x;
        self.camera_x = wrap_world_x(self.ship_x - self.camera_lead);
        self.step_stars(shortest_world_dx(old_camera, self.camera_x));

        if fire_edge && self.lasers.len() < MAX_LASERS {
            let nose = if self.ship_facing > 0.0 {
                self.camera_lead + 16.0
            } else {
                self.camera_lead - 1.0
            };
            self.lasers.push(LaserBeam {
                head: nose + self.ship_facing * LASER_SPEED,
                tail: nose,
                y: self.ship_y + 4.0,
                dir: self.ship_facing,
            });
            self.audio.play_sfx(SfxKind::Laser);
        }

        if bomb_edge && self.cur_player().smart_bombs > 0 {
            self.cur_player_mut().smart_bombs -= 1;
            self.activate_smart_bomb();
        }

        if hyper_edge {
            self.release_carried_humanoid();
            self.camera_x = self.rand_range(0.0, WORLD_WIDTH);
            self.ship_facing = if self.next_rand() & 1 == 0 { 1.0 } else { -1.0 };
            self.camera_lead = if self.ship_facing > 0.0 {
                SHIP_COL_RIGHT
            } else {
                SHIP_COL_LEFT
            };
            self.ship_x = wrap_world_x(self.camera_x + self.camera_lead);
            self.ship_y = self.rand_range(60.0, 200.0);
            self.ship_vx = 0.0;
            self.ship_vy = 0.0;
            self.lasers.clear();
            self.audio.set_thrust(false);
            self.hyper_timer = HYPERSPACE_FRAMES;
        }

        self.step_lasers();
        self.step_world();

        if self.hyper_timer == 0 {
            if let Some(hit) = self.find_player_collision() {
                self.resolve_player_collision(hit);
                self.trigger_player_death();
                return;
            }
        }

        let cur = &self.players[self.current_player];
        let wave_alive = cur.pending_landers > 0
            || cur.enemies.iter().any(|e| e.kind != EnemyKind::Baiter);
        if !wave_alive && self.planet_timer == 0 {
            self.cur_player_mut().enemies.clear();
            self.lasers.clear();
            self.shots.clear();
            self.audio.set_thrust(false);
            self.bonus_total = self.cur_player().alive_humanoids();
            self.bonus_shown = 0;
            self.mode = GameMode::WaveBonus;
            self.state_timer = WAVE_BONUS_FRAMES;
        }
    }

    /// Everything that keeps moving whether or not the ship is present.
    fn step_world(&mut self) {
        self.step_reinforcements();
        self.step_humanoids(self.hyper_timer == 0);
        self.step_enemies(self.hyper_timer == 0);
        self.step_shots();
        self.step_effects();
    }

    fn step_reinforcements(&mut self) {
        let cur = self.current_player;
        self.players[cur].wave_timer = self.players[cur].wave_timer.saturating_add(1);
        if self.players[cur].pending_landers > 0 {
            // A cleared sky brings the next group in early.
            let idle = self.players[cur].enemies.is_empty()
                && self.players[cur].spawn_timer < 9000
                && self.players[cur].spawn_timer > 60;
            if idle {
                self.players[cur].spawn_timer = 60;
            }
            if self.players[cur].spawn_timer > 0 {
                self.players[cur].spawn_timer -= 1;
            } else {
                self.players[cur].batches = self.players[cur].batches.saturating_add(1);
                self.players[cur].spawn_timer = self.params().batch_frames;
                self.spawn_lander_batch(cur);
                self.audio.play_sfx(SfxKind::WarpIn);
            }
        }

        // Baiters hurry stragglers along: the fewer enemies left, the faster the clock.
        let left = usize::from(self.players[cur].pending_landers)
            + self.players[cur].enemies.len();
        let rate = match left {
            0..=3 => 4,
            4..=8 => 2,
            _ => 1,
        };
        if self.players[cur].baiter_timer > rate {
            self.players[cur].baiter_timer -= rate;
        } else {
            self.players[cur].baiter_timer = (self.params().baiter_frames / 2).max(240);
            let x = self.camera_x + self.rand_range(40.0, FIELD_WIDTH - 40.0);
            let y = self.rand_range(50.0, 160.0);
            self.spawn_enemy(cur, EnemyKind::Baiter, x, y, 0.0, 0.5);
            self.audio.play_sfx(SfxKind::WarpIn);
        }
    }

    fn on_screen(&self, world_x: f32, margin: f32) -> bool {
        (-margin..FIELD_WIDTH + margin).contains(&world_to_screen_x(world_x, self.camera_x))
    }

    pub fn activate_smart_bomb(&mut self) {
        self.flash_timer = 8;
        let cam = self.camera_x;
        let visible = |x: f32| {
            (-8.0..FIELD_WIDTH).contains(&world_to_screen_x(x, cam))
        };
        let enemies = std::mem::take(&mut self.cur_player_mut().enemies);
        let (destroyed, kept): (Vec<_>, Vec<_>) = enemies
            .into_iter()
            .partition(|e| e.warp_timer == 0 && visible(e.x));
        self.cur_player_mut().enemies = kept;
        for e in destroyed {
            self.on_enemy_destroyed(e, false);
        }
        self.shots.retain(|s| !visible(s.x));
        self.audio.play_sfx(SfxKind::SmartBomb);
    }

    fn step_lasers(&mut self) {
        let cur = self.current_player;
        let mut kept = Vec::with_capacity(self.lasers.len());
        for mut l in std::mem::take(&mut self.lasers) {
            let from = l.head;
            l.head += l.dir * LASER_SPEED;
            l.tail += l.dir * LASER_TAIL_SPEED;
            let (lo, hi) = (from.min(l.head), from.max(l.head));
            let cam = self.camera_x;
            let hits = |x: f32, y: f32, w: f32, h: f32| {
                let sx = world_to_screen_x(x, cam);
                sx <= hi && sx + w >= lo && l.y >= y - 1.0 && l.y <= y + h
            };

            let enemy = self.players[cur].enemies.iter().position(|e| {
                let (w, h) = enemy_size(e.kind);
                e.warp_timer == 0 && hits(e.x, e.y, w, h)
            });
            if let Some(idx) = enemy {
                let e = self.players[cur].enemies.swap_remove(idx);
                self.on_enemy_destroyed(e, true);
                continue;
            }
            // Careless fire kills humanoids too.
            let human = self.players[cur].humanoids.iter().position(|h| {
                !matches!(h.state, HumanoidState::Dead | HumanoidState::CarriedByPlayer)
                    && hits(h.x, h.y, 3.0, 8.0)
            });
            if let Some(idx) = human {
                self.kill_humanoid(idx);
                continue;
            }
            if (0.0..FIELD_WIDTH).contains(&l.head) {
                kept.push(l);
            }
        }
        self.lasers = kept;
    }

    fn kill_humanoid(&mut self, idx: usize) {
        let cur = self.current_player;
        let (x, y) = {
            let h = &mut self.players[cur].humanoids[idx];
            h.state = HumanoidState::Dead;
            (h.x, h.y)
        };
        for e in &mut self.players[cur].enemies {
            if e.carrying_humanoid == Some(idx) {
                e.carrying_humanoid = None;
            }
        }
        self.add_burst(x, y, SPR_HUMANOID_0);
        self.audio.play_sfx(SfxKind::EnemyExplosion);
        if self.players[cur].alive_humanoids() == 0 {
            self.trigger_planet_explosion();
        }
    }

    fn on_enemy_destroyed(&mut self, e: Enemy, spawn_swarmers: bool) {
        let cur = self.current_player;
        self.award_points(cur, e.kind.points());
        self.audio.play_sfx(match e.kind {
            EnemyKind::Lander if e.carrying_humanoid.is_some() => SfxKind::AbductorHit,
            EnemyKind::Lander => SfxKind::LanderHit,
            EnemyKind::Mutant => SfxKind::MutantHit,
            EnemyKind::Bomber => SfxKind::BomberHit,
            EnemyKind::Pod => SfxKind::PodHit,
            EnemyKind::Swarmer | EnemyKind::Baiter => SfxKind::SwarmerHit,
        });
        self.add_burst(e.x, e.y, super::render::enemy_sprite(e.kind, 0));

        // A shot-down abductor drops its passenger.
        if let Some(h) = e
            .carrying_humanoid
            .and_then(|i| self.players[cur].humanoids.get_mut(i))
        {
            if h.state != HumanoidState::Dead {
                h.state = HumanoidState::Falling {
                    start_y_i16: h.y.round() as i16,
                };
                h.vy = 0.0;
            }
        }

        if spawn_swarmers && e.kind == EnemyKind::Pod {
            let speed = self.params().swarmer_vx;
            for _ in 0..6 {
                let dir = if self.next_rand() & 1 == 0 { 1.0 } else { -1.0 };
                let vy = self.rand_range(-1.0, 1.0);
                let vx = dir * speed * self.rand_range(0.8, 1.1);
                self.spawn_enemy(cur, EnemyKind::Swarmer, e.x + 2.0, e.y + 2.0, vx, vy);
                if let Some(s) = self.players[cur].enemies.last_mut() {
                    s.warp_timer = 0;
                }
            }
        }
    }

    fn step_humanoids(&mut self, allow_player_catch: bool) {
        let cur = self.current_player;
        for i in 0..self.players[cur].humanoids.len() {
            match self.players[cur].humanoids[i].state {
                HumanoidState::Dead => {}
                HumanoidState::Walking => {
                    let h = &self.players[cur].humanoids[i];
                    let nx = wrap_world_x(h.x + h.vx);
                    let ground = (self.terrain_height_at(nx) + h.depth).min(231.0);
                    let h = &mut self.players[cur].humanoids[i];
                    h.x = nx;
                    // Climb gently rather than teleporting along the ridge.
                    h.y += (ground - h.y).clamp(-0.25, 0.25);
                }
                HumanoidState::Abducted(eid) => {
                    let carrier = self.players[cur]
                        .enemies
                        .iter()
                        .find(|e| e.id == eid)
                        .map(|e| (e.x, e.y));
                    let h = &mut self.players[cur].humanoids[i];
                    if let Some((ex, ey)) = carrier {
                        h.x = wrap_world_x(ex + 3.0);
                        h.y = h.y.min(ey + 12.0);
                    } else {
                        h.state = HumanoidState::Falling {
                            start_y_i16: h.y.round() as i16,
                        };
                        h.vy = 0.0;
                    }
                }
                HumanoidState::Falling { .. } => {
                    self.step_falling_humanoid(i, allow_player_catch)
                }
                HumanoidState::CarriedByPlayer => {
                    let hx = wrap_world_x(self.ship_x + 6.0);
                    let ground = self.terrain_height_at(hx);
                    let hy = self.ship_y + 8.0;
                    let grounded = hy >= ground && !self.players[cur].planet_destroyed;
                    let h = &mut self.players[cur].humanoids[i];
                    h.x = hx;
                    h.y = hy;
                    if grounded {
                        h.state = HumanoidState::Walking;
                        h.depth = (hy - ground).clamp(0.0, 14.0);
                        self.carrying_humanoid = None;
                        self.award_points(cur, 500);
                        self.audio.play_sfx(SfxKind::HumanoidDrop);
                        self.popups.push(ScorePopup {
                            x: hx,
                            y: hy,
                            sprite: SPR_SCORE_500,
                            timer: 60,
                        });
                    }
                }
            }
        }
    }

    fn step_falling_humanoid(&mut self, i: usize, allow_catch: bool) {
        let cur = self.current_player;
        let (hx, hy, vy) = {
            let h = &mut self.players[cur].humanoids[i];
            h.vy += FALL_GRAVITY;
            h.y += h.vy;
            (h.x, h.y, h.vy)
        };

        if allow_catch && self.carrying_humanoid.is_none() {
            let dx = shortest_world_dx(self.ship_x, hx);
            if (-4.0..17.0).contains(&dx) && (-8.0..8.0).contains(&(hy - self.ship_y)) {
                self.players[cur].humanoids[i].state = HumanoidState::CarriedByPlayer;
                self.carrying_humanoid = Some(i);
                self.award_points(cur, 500);
                self.audio.play_sfx(SfxKind::HumanoidCatch);
                self.popups.push(ScorePopup {
                    x: self.ship_x,
                    y: self.ship_y - 12.0,
                    sprite: SPR_SCORE_500,
                    timer: 60,
                });
                return;
            }
        }

        let ground = self.terrain_height_at(hx);
        if hy < ground {
            return;
        }
        if vy > SAFE_LANDING_SPEED || self.players[cur].planet_destroyed {
            self.kill_humanoid(i);
        } else {
            let h = &mut self.players[cur].humanoids[i];
            h.vy = 0.0;
            h.depth = 2.0;
            h.state = HumanoidState::Walking;
            self.award_points(cur, 250);
            self.audio.play_sfx(SfxKind::HumanoidDrop);
            self.popups.push(ScorePopup {
                x: hx,
                y: ground,
                sprite: SPR_SCORE_250,
                timer: 60,
            });
        }
    }

    fn trigger_planet_explosion(&mut self) {
        let cur = self.current_player;
        if self.players[cur].planet_destroyed {
            return;
        }
        self.players[cur].planet_destroyed = true;
        self.planet_timer = 110;
        self.audio.play_sfx(SfxKind::PlanetExplosion);
        for e in &mut self.players[cur].enemies {
            if e.kind == EnemyKind::Lander {
                e.kind = EnemyKind::Mutant;
                e.carrying_humanoid = None;
                e.abduct_target = None;
            }
        }
    }

    /// The ground erupts along the bottom of the screen while the sky flashes.
    fn step_planet_destruction(&mut self) {
        self.planet_timer -= 1;
        if self.planet_timer % 3 == 0 {
            let x = self.camera_x + self.rand_range(0.0, FIELD_WIDTH);
            let y = self.rand_range(205.0, 232.0);
            self.add_burst(x, y, super::assets::SPR_RUBBLE);
        }
    }

    fn step_enemies(&mut self, allow_fire: bool) {
        let cur = self.current_player;
        let params = self.params();
        let mut planet_lost = false;

        for i in 0..self.players[cur].enemies.len() {
            if self.players[cur].enemies[i].warp_timer > 0 {
                self.players[cur].enemies[i].warp_timer -= 1;
                continue;
            }
            // Take the enemy out by value so helpers may borrow the game freely.
            let mut e = self.players[cur].enemies[i].clone();
            match e.kind {
                EnemyKind::Lander => planet_lost |= self.step_lander(&mut e, params),
                EnemyKind::Mutant => self.step_mutant(&mut e, params),
                EnemyKind::Bomber => {
                    if self.frame_count % 6 == u64::from(e.id % 6) {
                        e.vy = (e.vy + self.rand_range(-0.12, 0.12)).clamp(-0.9, 0.9);
                    }
                    e.x += e.vx;
                    e.y = wrap_playfield_y(e.y + e.vy);
                }
                EnemyKind::Pod => {
                    e.x += e.vx;
                    e.y = wrap_playfield_y(e.y + e.vy);
                }
                EnemyKind::Swarmer => {
                    // Overshoot, then swing back around.
                    let dx = shortest_world_dx(e.x, self.ship_x);
                    if dx.abs() > 150.0 && dx * e.vx < 0.0 {
                        e.vx = dx.signum() * params.swarmer_vx * self.rand_range(0.85, 1.15);
                    }
                    e.vy = (e.vy + (self.ship_y - e.y).signum() * 0.022).clamp(-2.0, 2.0);
                    e.x += e.vx;
                    e.y = (e.y + e.vy).clamp(PLAYFIELD_TOP, 236.0);
                }
                EnemyKind::Baiter => {
                    // Re-aims at irregular intervals, matching the ship's own speed.
                    if e.phase <= 0.0 {
                        let dx = shortest_world_dx(e.x, self.ship_x);
                        let dy = self.ship_y - e.y;
                        e.vx = if dx.abs() > 24.0 { dx.signum() * 2.0 } else { 0.25 } + self.ship_vx;
                        e.vy = if dy.abs() > 8.0 { dy.signum() * 0.5 } else { 0.0 };
                        e.phase = self.rand_range(8.0, 60.0);
                    }
                    e.phase -= 1.0;
                    e.x += e.vx;
                    e.y = (e.y + e.vy).clamp(PLAYFIELD_TOP, 230.0);
                }
            }
            e.x = wrap_world_x(e.x);

            if allow_fire && self.on_screen(e.x, 0.0) {
                if e.fire_timer > 0 {
                    e.fire_timer -= 1;
                } else {
                    e.fire_timer = self.enemy_fire(&e, params);
                }
            }
            self.players[cur].enemies[i] = e;
        }

        if planet_lost {
            self.trigger_planet_explosion();
        }
    }

    /// Returns true when the last humanoid has just been lost.
    fn step_lander(&mut self, e: &mut Enemy, params: WaveParams) -> bool {
        let cur = self.current_player;
        if let Some(h_idx) = e.carrying_humanoid {
            // Straight up; near the top, reel the victim in and mutate.
            let docked = self.players[cur].humanoids[h_idx].y <= e.y + 1.0;
            if e.y > PLAYFIELD_TOP + 4.0 {
                e.y -= params.lander_vy + 0.06;
            } else if !docked {
                let h = &mut self.players[cur].humanoids[h_idx];
                if h.y >= e.y + 11.0 {
                    self.audio.play_sfx(SfxKind::Mutate);
                }
                self.players[cur].humanoids[h_idx].y -= 1.0;
            } else {
                self.players[cur].humanoids[h_idx].state = HumanoidState::Dead;
                e.carrying_humanoid = None;
                e.kind = EnemyKind::Mutant;
                return self.players[cur].alive_humanoids() == 0;
            }
            return false;
        }

        // Each lander shadows one humanoid and drops on it once directly overhead.
        let valid = e.abduct_target.is_some_and(|i| {
            self.players[cur].humanoids[i].state == HumanoidState::Walking
        });
        if !valid {
            let n = self.players[cur].humanoids.len().max(1);
            let start = self.next_rand() as usize % n;
            e.abduct_target = (0..n)
                .map(|k| (start + k) % n)
                .find(|&k| {
                    self.players[cur]
                        .humanoids
                        .get(k)
                        .is_some_and(|h| h.state == HumanoidState::Walking)
                });
        }
        let target = e
            .abduct_target
            .map(|i| (i, self.players[cur].humanoids[i].x, self.players[cur].humanoids[i].y));

        let cruise_y = self.terrain_height_at(e.x) - 50.0;
        if let Some((i, hx, hy)) = target {
            let dx = shortest_world_dx(e.x + 3.0, hx);
            if dx.abs() < 2.0 && e.y >= cruise_y - 8.0 {
                let dy = hy - 12.0 - e.y;
                e.x += dx;
                if dy > params.lander_vy {
                    e.y += params.lander_vy;
                } else {
                    self.players[cur].humanoids[i].state = HumanoidState::Abducted(e.id);
                    e.carrying_humanoid = Some(i);
                    e.abduct_target = None;
                    self.audio.play_sfx(SfxKind::AbductAlert);
                }
                return false;
            }
        }
        e.x += e.vx;
        e.y += (cruise_y - e.y).clamp(-params.lander_vy, params.lander_vy);
        false
    }

    /// Mutants home horizontally, hovering jittery until close enough to dive.
    fn step_mutant(&mut self, e: &mut Enemy, params: WaveParams) {
        let dx = shortest_world_dx(e.x, self.ship_x);
        let dy = self.ship_y - e.y;
        e.x += dx.signum() * params.mutant_vx;
        if dx.abs() < 60.0 {
            e.y += dy.signum() * params.mutant_vy;
        } else if dy.abs() < 40.0 {
            e.y -= dy.signum() * params.mutant_vy;
        }
        if self.frame_count % 3 == 0 {
            e.x += self.rand_range(-1.5, 1.5);
            e.y += self.rand_range(-2.5, 2.5);
        }
        e.y = e.y.clamp(PLAYFIELD_TOP, 230.0);
    }

    /// Fires (or drops a mine) and returns the delay until the next attempt.
    fn enemy_fire(&mut self, e: &Enemy, params: WaveParams) -> u16 {
        let (limit, is_mine, sfx) = match e.kind {
            EnemyKind::Lander => (params.lander_shot * 3, false, Some(SfxKind::LanderShot)),
            EnemyKind::Mutant => (params.mutant_shot * 3, false, Some(SfxKind::MutantShot)),
            EnemyKind::Baiter => (params.mutant_shot * 2, false, Some(SfxKind::MutantShot)),
            EnemyKind::Swarmer => (params.swarmer_shot * 4, false, Some(SfxKind::SwarmerShot)),
            EnemyKind::Bomber => (60, true, None),
            EnemyKind::Pod => return 999,
        };
        if self.shots.len() < 20 {
            // Aimed to arrive in about 64 frames, with some scatter.
            let (vx, vy, ttl) = if is_mine {
                (0.0, 0.0, 80 + (self.next_rand() % 130) as u16)
            } else {
                let dx = shortest_world_dx(e.x, self.ship_x) + self.rand_range(-24.0, 24.0);
                let dy = self.ship_y - e.y + self.rand_range(-16.0, 16.0);
                (dx / 64.0 + self.ship_vx * 0.25, dy / 64.0, 160)
            };
            self.shots.push(EnemyShot {
                x: wrap_world_x(e.x + 4.0),
                y: e.y + 4.0,
                vx,
                vy,
                ttl,
                is_mine,
            });
            if let Some(sfx) = sfx {
                self.audio.play_sfx(sfx);
            }
        }
        12 + (self.next_rand() % u32::from(limit.max(1))) as u16
    }

    fn step_shots(&mut self) {
        let cam = self.camera_x;
        for s in &mut self.shots {
            s.x = wrap_world_x(s.x + s.vx);
            s.y += s.vy;
            s.ttl = s.ttl.saturating_sub(1);
        }
        self.shots.retain(|s| {
            s.ttl > 0
                && (PLAYFIELD_TOP..=PLAYFIELD_BOTTOM).contains(&s.y)
                && (s.is_mine || (0.0..FIELD_WIDTH).contains(&world_to_screen_x(s.x, cam)))
        });
    }

    fn find_player_collision(&self) -> Option<PlayerHit> {
        let overlaps = |x: f32, y: f32, w: f32, h: f32| {
            let dx = shortest_world_dx(self.ship_x, x);
            dx < 14.0 && dx + w > 1.0 && y < self.ship_y + 6.0 && y + h > self.ship_y + 1.0
        };
        let cur = self.cur_player();
        if let Some(i) = cur.enemies.iter().position(|e| {
            let (w, h) = enemy_size(e.kind);
            e.warp_timer == 0 && overlaps(e.x, e.y, w, h)
        }) {
            return Some(PlayerHit::Enemy(i));
        }
        self.shots
            .iter()
            .position(|s| overlaps(s.x - 1.0, s.y - 1.0, 3.0, 3.0))
            .map(PlayerHit::Shot)
    }

    /// Whatever killed the ship dies with it, and still scores.
    fn resolve_player_collision(&mut self, hit: PlayerHit) {
        let cur = self.current_player;
        match hit {
            PlayerHit::Enemy(i) => {
                let e = self.players[cur].enemies.swap_remove(i);
                self.on_enemy_destroyed(e, true);
            }
            PlayerHit::Shot(i) => {
                self.shots.swap_remove(i);
                self.award_points(cur, 25);
            }
        }
    }

    fn trigger_player_death(&mut self) {
        self.cur_player_mut().lives = self.cur_player().lives.saturating_sub(1);
        self.ship_thrusting = false;
        self.audio.set_thrust(false);
        self.audio.play_sfx(SfxKind::PlayerDeath);
        self.release_carried_humanoid();
        self.lasers.clear();
        self.mode = GameMode::PlayerDeath;
        self.state_timer = DEATH_FRAMES;
    }

    fn release_carried_humanoid(&mut self) {
        if let Some(hi) = self.carrying_humanoid.take() {
            let cur = self.current_player;
            if let Some(h) = self.players[cur].humanoids.get_mut(hi) {
                h.state = HumanoidState::Falling {
                    start_y_i16: h.y.round() as i16,
                };
                h.vy = 0.0;
            }
        }
    }

    /// The ship flashes, then bursts into an expanding disc of sparks.
    fn spawn_death_sparks(&mut self) {
        let (x, y) = (self.ship_x + 8.0, self.ship_y + 3.0);
        for _ in 0..128 {
            let ang = self.rand_range(0.0, std::f32::consts::TAU);
            let speed = 1.9 * self.rand_f32().sqrt();
            self.particles.push(Particle {
                x,
                y,
                vx: ang.cos() * speed,
                vy: ang.sin() * speed,
            });
        }
    }

    /// Frames since the ship was hit (only meaningful in `PlayerDeath`).
    pub fn death_age(&self) -> u16 {
        DEATH_FRAMES.saturating_sub(self.state_timer)
    }

    pub fn ship_flashing(&self) -> bool {
        self.mode == GameMode::PlayerDeath && self.death_age() < DEATH_FLASH_FRAMES
    }

    fn step_player_death(&mut self) {
        self.step_effects();
        if self.state_timer > 0 {
            self.state_timer -= 1;
        }
        if self.death_age() == DEATH_FLASH_FRAMES {
            self.spawn_death_sparks();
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
            self.rearm_enemies();
            self.reset_ship_for_turn();
            self.mode = GameMode::PlayerBanner;
            self.state_timer = TURN_START_FRAMES;
        }
    }

    /// The wave bonus is counted out one humanoid at a time, four frames apart.
    fn step_wave_bonus(&mut self) {
        let elapsed = WAVE_BONUS_FRAMES.saturating_sub(self.state_timer);
        if elapsed >= 7 && elapsed % 4 == 3 && self.bonus_shown < self.bonus_total {
            self.bonus_shown += 1;
            let value = self.bonus_per_humanoid();
            self.award_points(self.current_player, value);
        }
        self.state_timer = self.state_timer.saturating_sub(1);
        if self.state_timer == 0 {
            let cur = self.current_player;
            let next_wave = self.players[cur].wave.saturating_add(1);
            self.init_player_wave(cur, next_wave, false);
            self.reset_ship_for_turn();
            self.mode = GameMode::PlayerBanner;
            self.state_timer = TURN_START_FRAMES;
        }
    }

    pub fn bonus_per_humanoid(&self) -> u32 {
        100 * u32::from(self.cur_player().wave.clamp(1, 5))
    }

    /// Survivors re-materialize when a new turn begins.
    fn rearm_enemies(&mut self) {
        let cur = self.current_player;
        let params = WaveParams::for_wave(self.players[cur].wave, self.players[cur].batches);
        let p = &mut self.players[cur];
        p.baiter_timer = params.baiter_frames;
        p.enemies.retain(|e| e.kind != EnemyKind::Baiter);
        for e in &mut p.enemies {
            e.warp_timer = APPEAR_FRAMES;
            e.abduct_target = None;
            if e.carrying_humanoid.take().is_some() || e.kind == EnemyKind::Lander {
                e.y = 44.0;
                e.vy = params.lander_vy;
            }
        }
        let terrain = std::mem::take(&mut self.terrain);
        for h in &mut p.humanoids {
            if h.state != HumanoidState::Dead {
                h.state = HumanoidState::Walking;
                h.y = (terrain[h.x as usize % terrain.len()] + h.depth).min(231.0);
            }
        }
        self.terrain = terrain;
    }

    fn advance_after_player_out(&mut self) {
        if self.num_players == 2 {
            let other = 1 - self.current_player;
            if self.players[other].lives > 0 {
                self.current_player = other;
                self.rearm_enemies();
                self.reset_ship_for_turn();
                self.mode = GameMode::PlayerBanner;
                self.state_timer = TURN_START_FRAMES;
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
            self.enter_attract();
        }
    }

    fn step_effects(&mut self) {
        for p in &mut self.particles {
            p.x = wrap_world_x(p.x + p.vx);
            p.y += p.vy;
        }
        for b in &mut self.bursts {
            b.age += 1;
        }
        self.bursts.retain(|b| b.age < BURST_FRAMES);
        for p in &mut self.popups {
            p.timer = p.timer.saturating_sub(1);
        }
        self.popups.retain(|p| p.timer > 0);
    }

    fn add_burst(&mut self, x: f32, y: f32, sprite: Sprite4) {
        self.bursts.push(SpriteBurst { x, y, sprite, age: 0 });
    }

    /// Stars drift at half the scroll speed and twinkle by relocating.
    fn step_stars(&mut self, scroll: f32) {
        for s in &mut self.stars {
            s.x = (s.x - scroll * 0.5).rem_euclid(FIELD_WIDTH);
        }
        if self.frame_count % 8 == 0 && !self.stars.is_empty() {
            let i = self.next_rand() as usize % self.stars.len();
            let x = self.rand_range(0.0, FIELD_WIDTH);
            let y = self.rand_range(PLAYFIELD_TOP + 2.0, 176.0);
            let color = (self.next_rand() % 6) as u8;
            self.stars[i] = Star { x, y, color, lit: true };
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
}

#[derive(Clone, Copy, Debug)]
enum PlayerHit {
    Enemy(usize),
    Shot(usize),
}

/// Collision footprint in pixels.
fn enemy_size(kind: EnemyKind) -> (f32, f32) {
    match kind {
        EnemyKind::Lander | EnemyKind::Mutant => (9.0, 8.0),
        EnemyKind::Bomber => (6.0, 7.0),
        EnemyKind::Pod => (7.0, 7.0),
        EnemyKind::Swarmer => (5.0, 4.0),
        EnemyKind::Baiter => (11.0, 4.0),
    }
}

/// Bombers and pods leave by the bottom of the playfield and re-enter at the top.
fn wrap_playfield_y(y: f32) -> f32 {
    PLAYFIELD_TOP + (y - PLAYFIELD_TOP).rem_euclid(PLAYFIELD_BOTTOM - PLAYFIELD_TOP)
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
