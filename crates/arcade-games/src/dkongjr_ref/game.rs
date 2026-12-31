//! Donkey Kong Jr. simulation (224x256).
//!
//! Stage geometry, speeds, the jump arc and the timers follow measurements of the arcade
//! machine running in MAME; no ROM data is used. One `step_frame` is one video frame.
//! Actor `x` is the horizontal centre and `y` the feet, in screen pixels.

use super::audio::{DkongJrAudio, MusicKind, SfxKind, SAMPLES_PER_FRAME};
pub use super::stages::{Platform, PlatStyle, Vine, VineStyle};

pub const SCREEN_WIDTH: usize = 224;
pub const SCREEN_HEIGHT: usize = 256;
/// The picture is drawn at this many pixels per playfield unit.
pub const RENDER_SCALE: usize = 4;
pub const FRAME_WIDTH: usize = SCREEN_WIDTH * RENDER_SCALE;
pub const FRAME_HEIGHT: usize = SCREEN_HEIGHT * RENDER_SCALE;
/// Arcade video refresh: 6.144 MHz / (384 * 264).
pub const FRAME_RATE: f64 = 6_144_000.0 / (384.0 * 264.0);

const WALK_SPEED: f32 = 0.75;
/// Height above the take-off point for each frame of a jump (41 frames in the air).
const JUMP_ARC: [i8; 41] = [
    2, 3, 4, 5, 6, 7, 8, 9, 9, 10, 11, 11, 12, 12, 13, 13, 13, 13, 14, 14, 14, 14, 13, 13, 13, 13,
    12, 12, 11, 11, 10, 9, 9, 8, 7, 6, 5, 4, 3, 2, 0,
];
pub const CLIMB_2VINE_UP: f32 = 3.0 / 5.0;
pub const CLIMB_2VINE_DOWN: f32 = 3.0 / 4.0;
pub const CLIMB_1VINE_UP: f32 = 2.0 / 7.0;
pub const CLIMB_1VINE_DOWN: f32 = 3.0 / 2.0;
/// Hands are this far above the feet while hanging.
const REACH: f32 = 16.0;
/// Widest gap between two vines that can be held at once.
const SPAN: f32 = 34.0;
/// A single-vine hang sits this far to one side of the vine.
const HANG: f32 = 8.0;
/// Horizontal distance within which a leap catches a vine.
const CATCH: f32 = 5.0;
const FALL_LIMIT: f32 = 48.0;
const EXTRA_LIFE_SCORE: u32 = 10_000;

const RED_WALK: f32 = 0.344;
const RED_DOWN: f32 = 0.625;
const RED_UP: f32 = 0.219;
const BLUE_SPEED: f32 = 1.0;
const BIRD_SPEED: f32 = 1.0;
const SPARK_SPEED: f32 = 1.0;

pub const INTRO_FRAMES: u32 = 806;
pub const DEATH_FRAMES: u32 = 267;
pub const CLEAR_FRAMES: u32 = 410;
pub const RESCUE_FRAMES: u32 = 420;
/// Attract segments: scores, demo, title, then again with a longer demo.
const ATTRACT: [(AttractPage, u32); 6] = [
    (AttractPage::Scores, 500),
    (AttractPage::Demo, 1440),
    (AttractPage::Title, 620),
    (AttractPage::Scores, 500),
    (AttractPage::Demo, 2220),
    (AttractPage::Title, 620),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttractPage {
    Scores,
    Demo,
    Title,
}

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

    /// Stages played on each level; level 3 and later play all four.
    pub fn order(level: u8) -> &'static [StageKind] {
        use StageKind::*;
        match level {
            0 | 1 => &[Vines1, Chains4],
            2 => &[Vines1, Springboard2, Chains4],
            _ => &[Vines1, Springboard2, Hideout3, Chains4],
        }
    }

    /// Frames between 100-point drops of the bonus counter.
    pub fn bonus_period(self) -> u32 {
        match self {
            StageKind::Vines1 | StageKind::Hideout3 => 160,
            StageKind::Springboard2 | StageKind::Chains4 => 120,
        }
    }

    fn music(self) -> MusicKind {
        match self {
            StageKind::Vines1 => MusicKind::Vines,
            StageKind::Springboard2 => MusicKind::Spring,
            StageKind::Hideout3 => MusicKind::Hideout,
            StageKind::Chains4 => MusicKind::Chains,
        }
    }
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
    pub kind: u8, // 0 = cherries, 1 = bananas, 2 = apple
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
    /// Vine being climbed, or for sparks the pipe being circled.
    pub vine_idx: usize,
    pub anim: u32,
    pub alive: bool,
    /// Nitpickers: frames to the next egg. Sparks: distance travelled along the pipe.
    pub egg_timer: u32,
}

impl Enemy {
    pub fn new(kind: EnemyKind, x: f32, y: f32) -> Self {
        Self { kind, x, y, vx: 0.0, vy: 0.0, on_vine: false, vine_idx: 0, anim: 0, alive: true, egg_timer: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChainKey {
    pub x: f32,
    pub y: f32,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ScorePopup {
    pub x: f32,
    pub y: f32,
    pub points: u32,
    pub timer: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Junior {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing_right: bool,
    pub on_ground: bool,
    pub on_vine: bool,
    pub two_vines: bool,
    pub walk_anim: u32,
    pub climb_anim: u32,
    pub alive: bool,
    pub fall_start_y: f32,
    /// Frames since take-off and the take-off height while following the jump arc.
    pub jump: Option<(usize, f32)>,
}

impl Junior {
    pub fn at(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            facing_right: true,
            on_ground: true,
            on_vine: false,
            two_vines: false,
            walk_anim: 0,
            climb_anim: 0,
            alive: true,
            fall_start_y: y,
            jump: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerState {
    pub score: u32,
    pub lives: u8,
    pub level: u8,
    pub stage: StageKind,
    /// Position of `stage` within the level's stage order.
    pub step: usize,
    pub extra_life_awarded: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self { score: 0, lives: 3, level: 1, stage: StageKind::Vines1, step: 0, extra_life_awarded: false }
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
    /// Index into the attract segments and frames spent in the current one.
    pub attract_segment: usize,
    pub attract_timer: u32,
    pub bonus: u32,
    pub bonus_tick: u32,
    rng: u32,

    pub jr: Junior,
    pub mario_x: f32,
    pub mario_y: f32,
    pub mario_whip_timer: u32,
    pub cage_x: f32,
    pub cage_y: f32,
    /// The goal key on top of stages other than the chains.
    pub key: Option<(f32, f32)>,
    pub spring: Option<(f32, f32)>,
    pub spring_anim: u32,

    pub platforms: Vec<Platform>,
    pub moving_plats: Vec<MovingPlat>,
    pub vines: Vec<Vine>,
    pub fruits: Vec<Fruit>,
    pub enemies: Vec<Enemy>,
    pub chain_keys: Vec<ChainKey>,
    pub popups: Vec<ScorePopup>,
    pub enemy_spawn_timer: u32,

    prev: GameInputs,
}

impl DkongJrGame {
    pub fn new(free_play: bool) -> Self {
        let hs = |i: &[u8; 3], score| HighScoreEntry { initials: *i, score };
        let mut g = Self {
            framebuffer: vec![0; FRAME_WIDTH * FRAME_HEIGHT * 4],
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
                hs(b"HAM", 7650),
                hs(b"MIY", 6100),
                hs(b"ZOO", 5950),
                hs(b"MSA", 5050),
                hs(b"SEP", 4300),
            ],
            entry_initials: *b"AAA",
            entry_cursor: 0,
            entry_blink: 0,
            frame_count: 0,
            state_timer: 0,
            attract_segment: 0,
            attract_timer: 0,
            bonus: 5000,
            bonus_tick: 0,
            rng: 0x51A7_1982,
            jr: Junior::at(16.0, 240.0),
            mario_x: 60.0,
            mario_y: 72.0,
            mario_whip_timer: 0,
            cage_x: 4.0,
            cage_y: 39.0,
            key: None,
            spring: None,
            spring_anim: 0,
            platforms: Vec::new(),
            moving_plats: Vec::new(),
            vines: Vec::new(),
            fruits: Vec::new(),
            enemies: Vec::new(),
            chain_keys: Vec::new(),
            popups: Vec::new(),
            enemy_spawn_timer: 0,
            prev: GameInputs::default(),
        };
        g.load_stage(StageKind::Vines1, 1);
        g.render();
        g
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.attract_segment = 0;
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

    pub fn attract_page(&self) -> AttractPage {
        ATTRACT[self.attract_segment].0
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    /// The attract demo makes no sound.
    fn sfx(&mut self, kind: SfxKind) {
        if self.mode != GameMode::Attract {
            self.audio.play_sfx(kind);
        }
    }

    pub fn add_score(&mut self, pts: u32) {
        if self.mode == GameMode::Attract {
            return;
        }
        let p = &mut self.players[self.active_player];
        p.score = p.score.saturating_add(pts);
        self.high_score = self.high_score.max(p.score);
        if !p.extra_life_awarded && p.score >= EXTRA_LIFE_SCORE {
            p.extra_life_awarded = true;
            p.lives = p.lives.saturating_add(1);
            self.sfx(SfxKind::ExtraLife);
        }
    }

    fn popup(&mut self, x: f32, y: f32, points: u32) {
        self.popups.push(ScorePopup { x, y, points, timer: 48 });
    }

    pub fn start_new_game(&mut self, two_player: bool) {
        self.two_player = two_player;
        self.active_player = 0;
        self.players = [PlayerState::default(); 2];
        self.mode = GameMode::IntroCage;
        self.state_timer = 0;
        self.load_stage(StageKind::Vines1, 1);
        self.audio.stop_all();
        self.audio.play_sfx(SfxKind::IntroCage);
    }

    pub fn load_stage(&mut self, kind: StageKind, level: u8) {
        let s = super::stages::layout(kind);
        self.stage = kind;
        self.platforms = s.platforms;
        self.moving_plats = s.moving;
        self.vines = s.vines;
        self.fruits = s.fruits;
        self.chain_keys = s.chain_keys;
        self.key = s.key;
        self.spring = s.spring;
        self.spring_anim = 0;
        self.mario_x = s.mario.0;
        self.mario_y = s.mario.1;
        self.mario_whip_timer = 0;
        self.cage_x = s.cage.0;
        self.cage_y = s.cage.1;
        self.jr = Junior::at(s.start.0, s.start.1);
        self.enemies.clear();
        self.popups.clear();
        self.bonus = (5000 + u32::from(level.saturating_sub(1)) * 1000).min(8000);
        self.bonus_tick = kind.bonus_period() * 2;
        self.enemy_spawn_timer = 40;

        match kind {
            StageKind::Hideout3 => {
                for (pipe, kind) in [(1, EnemyKind::SparkRed), (2, EnemyKind::SparkBlue), (4, EnemyKind::SparkBlue)] {
                    self.spawn_spark(pipe, kind);
                }
            }
            StageKind::Springboard2 => {
                let mut bird = Enemy::new(EnemyKind::Nitpicker, 120.0, 96.0);
                bird.vx = -BIRD_SPEED;
                bird.egg_timer = 140;
                self.enemies.push(bird);
            }
            StageKind::Chains4 => {
                let mut bird = Enemy::new(EnemyKind::Nitpicker, 208.0, 104.0);
                bird.vx = -BIRD_SPEED;
                self.enemies.push(bird);
            }
            StageKind::Vines1 => {}
        }
    }

    fn spawn_spark(&mut self, pipe: usize, kind: EnemyKind) {
        let mut e = Enemy::new(kind, 0.0, 0.0);
        e.vine_idx = pipe;
        e.egg_timer = 40 + pipe as u32 * 50;
        self.place_spark(&mut e);
        self.enemies.push(e);
    }

    /// Sparks circle the outline of a pipe: along the top, then back underneath.
    fn place_spark(&self, e: &mut Enemy) {
        let pipes: Vec<&Platform> = self.platforms.iter().filter(|p| p.style == PlatStyle::Pipe).collect();
        let p = pipes[e.vine_idx % pipes.len()];
        let (w, h) = (p.x1 - p.x0, 16.0);
        let d = e.egg_timer as f32 % (2.0 * (w + h));
        let (x, y) = if d < w {
            (p.x0 + d, p.y)
        } else if d < w + h {
            (p.x1, p.y + d - w)
        } else if d < 2.0 * w + h {
            (p.x1 - (d - w - h), p.y + h)
        } else {
            (p.x0, p.y + h - (d - 2.0 * w - h))
        };
        e.x = x;
        e.y = y + 4.0;
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);
        let prev = self.prev;
        let start1 = inputs.start1 && !prev.start1;
        let start2 = inputs.start2 && !prev.start2;
        if (inputs.coin1 && !prev.coin1) || (inputs.coin2 && !prev.coin2) {
            self.credits = (self.credits + 1).min(99);
            self.audio.play_sfx(SfxKind::Coin);
        }

        match self.mode {
            GameMode::Attract => {
                if start1 && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.start_new_game(false);
                } else if start2 && (self.free_play || self.credits >= 2) {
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
                if self.state_timer >= INTRO_FRAMES || (inputs.jump && !prev.jump && self.state_timer > 30) {
                    self.begin_play();
                }
            }
            GameMode::Playing => {
                let mut active = inputs;
                if self.two_player && self.active_player == 1 {
                    active.up |= inputs.p2_up;
                    active.down |= inputs.p2_down;
                    active.left |= inputs.p2_left;
                    active.right |= inputs.p2_right;
                    active.jump |= inputs.p2_jump;
                }
                self.step_playing(active);
            }
            GameMode::PlayerDeath => {
                self.state_timer += 1;
                if self.state_timer >= DEATH_FRAMES {
                    self.after_death();
                }
            }
            GameMode::StageClear => {
                self.state_timer += 1;
                if self.state_timer >= CLEAR_FRAMES {
                    self.advance_stage();
                }
            }
            GameMode::VictoryRescue => {
                self.state_timer += 1;
                // The cage drops open and Mario flees.
                if self.state_timer < 90 {
                    self.cage_y = (self.cage_y + 1.5).min(150.0);
                    self.mario_x += 1.4;
                }
                if self.state_timer >= RESCUE_FRAMES {
                    self.advance_stage();
                }
            }
            GameMode::HighScoreEntry => self.step_entry(inputs, start1),
            GameMode::GameOver => {
                self.state_timer += 1;
                if start1 && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.start_new_game(false);
                } else if self.state_timer >= 180 {
                    self.mode = GameMode::Attract;
                    self.attract_segment = 0;
                    self.attract_timer = 0;
                    self.load_stage(StageKind::Vines1, 1);
                }
            }
        }

        self.prev = inputs;
        self.audio.step_frame_audio(&mut self.audio_samples);
        self.render();
    }

    fn begin_play(&mut self) {
        self.mode = GameMode::Playing;
        self.state_timer = 0;
        self.audio.stop_all();
        self.audio.set_music(self.stage.music());
    }

    /// Loads the active player's stage and resumes play.
    fn resume(&mut self) {
        let p = *self.cur_player();
        self.load_stage(p.stage, p.level);
        self.begin_play();
    }

    fn advance_stage(&mut self) {
        let p = &mut self.players[self.active_player];
        p.step += 1;
        if p.step >= StageKind::order(p.level).len() {
            p.step = 0;
            p.level = p.level.saturating_add(1);
        }
        p.stage = StageKind::order(p.level)[p.step];
        self.resume();
    }

    fn after_death(&mut self) {
        let other = 1 - self.active_player;
        let p = &mut self.players[self.active_player];
        p.lives = p.lives.saturating_sub(1);
        let lives = p.lives;
        if self.two_player && self.players[other].lives > 0 {
            self.active_player = other;
            self.resume();
        } else if lives > 0 {
            self.resume();
        } else {
            let best = self.players[0].score.max(self.players[1].score);
            self.state_timer = 0;
            if best > self.high_scores.last().map_or(0, |h| h.score) {
                self.mode = GameMode::HighScoreEntry;
                self.entry_initials = *b"AAA";
                self.entry_cursor = 0;
                self.entry_blink = 0;
            } else {
                self.mode = GameMode::GameOver;
            }
        }
    }

    fn step_entry(&mut self, inputs: GameInputs, start: bool) {
        let prev = self.prev;
        self.entry_blink = self.entry_blink.wrapping_add(1);
        let c = self.entry_cursor;
        if inputs.up && !prev.up {
            let v = self.entry_initials[c];
            self.entry_initials[c] = if v >= b'Z' { b'A' } else { v + 1 };
        }
        if inputs.down && !prev.down {
            let v = self.entry_initials[c];
            self.entry_initials[c] = if v <= b'A' { b'Z' } else { v - 1 };
        }
        if inputs.left && !prev.left && c > 0 {
            self.entry_cursor -= 1;
        }
        if inputs.right && !prev.right && c < 2 {
            self.entry_cursor += 1;
        }
        let jump = inputs.jump && !prev.jump;
        if jump && self.entry_cursor < 2 {
            self.entry_cursor += 1;
        } else if jump || start {
            let score = self.players[0].score.max(self.players[1].score);
            self.high_scores.push(HighScoreEntry { initials: self.entry_initials, score });
            self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
            self.high_scores.truncate(5);
            self.mode = GameMode::GameOver;
            self.state_timer = 0;
        }
    }

    fn step_attract(&mut self) {
        self.attract_timer += 1;
        if self.attract_timer >= ATTRACT[self.attract_segment].1 {
            self.attract_timer = 0;
            self.attract_segment = (self.attract_segment + 1) % ATTRACT.len();
            if self.attract_page() == AttractPage::Demo {
                self.load_stage(StageKind::Vines1, 1);
            }
        }
        if self.attract_page() == AttractPage::Demo {
            let ai = self.demo_inputs();
            self.step_playing(ai);
            if !self.jr.alive {
                self.load_stage(StageKind::Vines1, 1);
            }
        }
    }

    /// The demo climbs the left vines, crosses the middle ledge and leaps to the long vine.
    fn demo_inputs(&self) -> GameInputs {
        let jr = self.jr;
        let mut ai = GameInputs::default();
        if jr.on_vine && jr.x < 60.0 {
            // Climb to the height of the ledge, then step across onto it.
            ai.up = jr.y > 170.0;
            ai.right = !ai.up;
        } else if jr.on_vine {
            ai.up = (self.attract_timer / 360) % 2 == 0;
            ai.down = !ai.up;
        } else if jr.on_ground && jr.y > 200.0 {
            ai.right = self.attract_timer < 12;
            ai.up = !ai.right;
        } else {
            ai.right = true;
            ai.jump = jr.on_ground && jr.x >= 80.0;
        }
        ai
    }

    fn step_playing(&mut self, inputs: GameInputs) {
        if self.bonus_tick > 0 {
            self.bonus_tick -= 1;
        } else {
            self.bonus_tick = self.stage.bonus_period() - 1;
            if self.bonus >= 100 {
                self.bonus -= 100;
            } else {
                self.trigger_death();
                return;
            }
        }

        for i in 0..self.moving_plats.len() {
            let mp = &mut self.moving_plats[i];
            mp.x += mp.vx;
            if mp.x <= mp.min_x || mp.x + mp.w >= mp.max_x {
                mp.vx = -mp.vx;
                mp.x = mp.x.clamp(mp.min_x, mp.max_x - mp.w);
            }
        }
        self.spring_anim = self.spring_anim.saturating_sub(1);
        self.mario_whip_timer = self.mario_whip_timer.saturating_sub(1);

        self.update_junior(inputs);
        if !self.jr.alive {
            return;
        }
        self.update_fruits();
        self.update_chain_keys();
        self.update_enemies();

        for p in &mut self.popups {
            p.timer = p.timer.saturating_sub(1);
        }
        self.popups.retain(|p| p.timer > 0);

        if let Some((kx, ky)) = self.key {
            if (self.jr.x - kx).abs() < 12.0 && (self.jr.y - REACH - ky).abs() < 16.0 && self.mode == GameMode::Playing {
                let b = self.bonus;
                self.add_score(b);
                self.mode = GameMode::StageClear;
                self.state_timer = 0;
                self.audio.stop_all();
                self.sfx(SfxKind::StageClear);
            }
        }
    }

    /// Vines the hands can reach at height `hands`, as x positions.
    fn vines_at(&self, hands: f32) -> impl Iterator<Item = f32> + '_ {
        self.vines.iter().filter(move |v| hands >= v.y_top - 6.0 && hands <= v.y_bot + 4.0).map(|v| v.x)
    }

    /// Grip at `x`: `Some(true)` two hands, `Some(false)` one hand, `None` nothing to hold.
    fn grip(&self, x: f32, hands: f32) -> Option<bool> {
        let mut xs: Vec<f32> = self.vines_at(hands).collect();
        xs.sort_by(f32::total_cmp);
        if xs.windows(2).any(|w| w[1] - w[0] <= SPAN && x > w[0] + 2.0 && x < w[1] - 2.0 && (x - (w[0] + w[1]) / 2.0).abs() <= 5.0) {
            return Some(true);
        }
        let near = xs.iter().any(|v| (x - v).abs() <= HANG + 1.0);
        let between = xs.windows(2).any(|w| w[1] - w[0] <= SPAN && x >= w[0] && x <= w[1]);
        (near || between).then_some(false)
    }

    fn grab(&mut self, hands_x: f32) {
        let jr = &mut self.jr;
        jr.on_vine = true;
        jr.on_ground = false;
        jr.jump = None;
        jr.vx = 0.0;
        jr.vy = 0.0;
        // Settle to whichever side of the vine Junior came from.
        let side = if jr.x < hands_x && hands_x > 2.0 * HANG { -HANG } else { HANG };
        // Pull up onto the vine when it ends above the hands.
        let bottom = self.vines.iter().filter(|v| v.x == hands_x && jr.y - REACH >= v.y_top - 8.0).map(|v| v.y_bot);
        if let Some(bottom) = bottom.min_by(|a, b| (a - jr.y).abs().total_cmp(&(b - jr.y).abs())) {
            jr.y = jr.y.min(bottom + REACH);
        }
        jr.x = hands_x + side;
        jr.facing_right = side < 0.0;
        jr.two_vines = false;
    }

    fn land(&mut self, y: f32) {
        let jr = &mut self.jr;
        let fall = y - jr.fall_start_y;
        jr.y = y;
        jr.vy = 0.0;
        jr.vx = 0.0;
        jr.jump = None;
        jr.on_ground = true;
        jr.on_vine = false;
        jr.two_vines = false;
        jr.fall_start_y = y;
        if fall > FALL_LIMIT {
            self.trigger_death();
        }
    }

    fn drop_off(&mut self) {
        let jr = &mut self.jr;
        jr.on_vine = false;
        jr.on_ground = false;
        jr.two_vines = false;
        jr.vy = 1.0;
        jr.fall_start_y = jr.y;
    }

    fn update_vine(&mut self, inputs: GameInputs) {
        let hands = self.jr.y - REACH;
        let Some(two) = self.grip(self.jr.x, hands) else {
            self.drop_off();
            return;
        };
        self.jr.two_vines = two;
        let (up, down) = if two { (CLIMB_2VINE_UP, CLIMB_2VINE_DOWN) } else { (CLIMB_1VINE_UP, CLIMB_1VINE_DOWN) };
        let mut moved = false;

        let dir = i8::from(inputs.right) - i8::from(inputs.left);
        if dir != 0 {
            let d = f32::from(dir);
            self.jr.facing_right = dir > 0;
            let nx = (self.jr.x + d).clamp(8.0, SCREEN_WIDTH as f32 - 8.0);
            // Step off onto a ledge level with the feet.
            if let Some(sy) = self.find_support_y(nx + d * 4.0, self.jr.y - 6.0, self.jr.y + 6.0) {
                // Both feet onto the ledge, not just the leading one.
                self.jr.x = nx + d * 4.0;
                self.land(sy);
                return;
            }
            if self.grip(nx, hands).is_some() {
                self.jr.x = nx;
                moved = true;
            }
        } else if inputs.up {
            let top = self
                .vines
                .iter()
                .filter(|v| (v.x - self.jr.x).abs() <= SPAN / 2.0 + 2.0 && hands <= v.y_bot + 4.0 && hands >= v.y_top - 6.0)
                .map(|v| v.y_top)
                .fold(f32::MAX, f32::min);
            let ny = (self.jr.y - up).max(top + REACH - 4.0).min(self.jr.y);
            moved = ny < self.jr.y;
            self.jr.y = ny;
        } else if inputs.down {
            let ny = self.jr.y + down;
            if let Some(sy) = self.find_support_y(self.jr.x, self.jr.y - 1.0, ny) {
                self.land(sy);
                return;
            }
            // Stop at the bottom end rather than sliding off it.
            if self.grip(self.jr.x, ny - REACH).is_some() {
                self.jr.y = ny;
                moved = true;
            }
        }
        if moved {
            self.jr.climb_anim += 1;
            let period = if inputs.up { 28 } else if inputs.down { 8 } else { 16 };
            if self.jr.climb_anim % period == 1 {
                self.sfx(SfxKind::VineClimb);
            }
        }
    }

    fn update_junior(&mut self, inputs: GameInputs) {
        let jump_edge = inputs.jump && !self.prev.jump;
        if self.jr.on_vine {
            self.update_vine(inputs);
            return;
        }

        if self.jr.on_ground {
            self.jr.vx = 0.0;
            if inputs.left != inputs.right {
                self.jr.facing_right = inputs.right;
                self.jr.vx = if inputs.right { WALK_SPEED } else { -WALK_SPEED };
            }
            if inputs.up || inputs.down {
                // Reaching up stretches a little further than hanging.
                let hands = if inputs.down { self.jr.y + 4.0 } else { self.jr.y - REACH - 4.0 };
                let near = self.vines_at(hands).filter(|v| (self.jr.x - v).abs() <= 12.0).min_by(|a, b| {
                    (self.jr.x - a).abs().total_cmp(&(self.jr.x - b).abs())
                });
                if let Some(v) = near {
                    self.grab(v);
                    if inputs.down {
                        self.jr.y += REACH + 4.0;
                    }
                    return;
                }
            }
            if jump_edge {
                self.jr.on_ground = false;
                self.jr.jump = Some((0, self.jr.y));
                self.jr.fall_start_y = self.jr.y;
                self.sfx(SfxKind::Jump);
                // The arc starts on the next frame, as on the arcade.
                return;
            } else if self.jr.vx != 0.0 {
                self.jr.walk_anim += 1;
                if self.jr.walk_anim % 16 == 1 {
                    self.sfx(SfxKind::Step);
                }
            }
        }

        // Carried by a moving platform.
        if self.jr.on_ground {
            if let Some(mp) = self.moving_plats.iter().find(|m| {
                self.jr.x >= m.x - 4.0 && self.jr.x <= m.x + m.w + 4.0 && (self.jr.y - m.y).abs() <= 3.0
            }) {
                self.jr.x += mp.vx;
            }
        }

        let prev_y = self.jr.y;
        self.jr.x = (self.jr.x + self.jr.vx).clamp(8.0, SCREEN_WIDTH as f32 - 8.0);

        if !self.jr.on_ground {
            match self.jr.jump {
                Some((t, base)) if t < JUMP_ARC.len() => {
                    self.jr.y = base - f32::from(JUMP_ARC[t]);
                    self.jr.vy = self.jr.y - prev_y;
                    self.jr.jump = Some((t + 1, base));
                    if t < 22 {
                        self.jr.fall_start_y = base;
                    }
                }
                _ => {
                    self.jr.jump = None;
                    self.jr.vy = (self.jr.vy + 0.12).min(3.0);
                    self.jr.y += self.jr.vy;
                }
            }
        }

        if let Some((sx, sy)) = self.spring {
            if self.jr.vy > 0.0 && (self.jr.x - sx).abs() < 12.0 && self.jr.y >= sy && prev_y <= sy + 4.0 {
                self.jr.jump = None;
                self.jr.on_ground = false;
                self.jr.vy = -4.6;
                self.jr.vx = if inputs.left { -WALK_SPEED } else { WALK_SPEED };
                self.jr.y = sy;
                self.jr.fall_start_y = 0.0;
                self.spring_anim = 16;
                self.sfx(SfxKind::SpringBounce);
                return;
            }
        }
        // Rising off the springboard does not count towards a fall.
        if self.jr.jump.is_none() && self.jr.vy < 0.0 {
            self.jr.fall_start_y = self.jr.y;
        }

        if !self.jr.on_ground {
            // Leaping into a vine catches it.
            let hands = self.jr.y - REACH;
            let caught = self.vines_at(hands).find(|v| (self.jr.x - v).abs() <= CATCH);
            // Only a leap or a spring launch catches; a plain fall does not.
            if let (Some(v), true) = (caught, self.jr.jump.is_some() && self.jr.vy <= 0.0 || self.jr.vy < 0.0) {
                self.grab(v);
                return;
            }
        }

        if self.jr.on_ground || self.jr.vy >= 0.0 {
            match self.find_support_y(self.jr.x, prev_y - 2.0, self.jr.y + 3.0) {
                Some(sy) if self.jr.on_ground || self.jr.y >= sy => self.land(sy),
                Some(_) => {}
                None if self.jr.on_ground => self.drop_off(),
                None => {}
            }
        }
        if self.jr.alive && self.jr.y >= 254.0 {
            self.trigger_death();
        }
    }

    fn find_support_y(&self, x: f32, y_min: f32, y_max: f32) -> Option<f32> {
        let fixed = self.platforms.iter().map(|p| (p.x0, p.x1, p.y));
        let moving = self.moving_plats.iter().map(|m| (m.x, m.x + m.w, m.y));
        fixed
            .chain(moving)
            .filter(|&(x0, x1, y)| x >= x0 - 3.0 && x <= x1 + 3.0 && y >= y_min && y <= y_max)
            .map(|p| p.2)
            .min_by(f32::total_cmp)
    }

    fn update_fruits(&mut self) {
        for i in 0..self.fruits.len() {
            let f = self.fruits[i];
            if f.state == 0 {
                if (self.jr.x - f.x).abs() < 12.0 && (self.jr.y - 10.0 - f.y).abs() < 13.0 {
                    self.fruits[i].state = 1;
                    self.fruits[i].vy = 2.6;
                    if self.mode != GameMode::Attract {
                        self.add_score(400);
                    }
                    self.popup(f.x, f.y - 8.0, 400);
                    self.sfx(SfxKind::FruitDrop);
                }
            } else if f.state == 1 {
                self.fruits[i].y += f.vy;
                let (fx, fy) = (f.x, self.fruits[i].y);
                for j in 0..self.enemies.len() {
                    let e = self.enemies[j];
                    if e.alive && (e.x - fx).abs() < 12.0 && (e.y - 6.0 - fy).abs() < 12.0 {
                        self.enemies[j].alive = false;
                        self.fruits[i].kills += 1;
                        let pts = [800, 1200, 1600][usize::from(self.fruits[i].kills - 1).min(2)];
                        self.add_score(pts);
                        self.popup(e.x, e.y - 12.0, pts);
                        self.sfx(SfxKind::FruitCrush);
                    }
                }
                if fy > 250.0 {
                    self.fruits[i].state = 2;
                }
            }
        }
        self.enemies.retain(|e| e.alive);
    }

    fn update_chain_keys(&mut self) {
        if self.stage != StageKind::Chains4 {
            return;
        }
        let mut locked = None;
        for k in &mut self.chain_keys {
            let hands = self.jr.y - REACH;
            if !k.locked && self.jr.on_vine && (self.jr.x - k.x).abs() <= 13.0 && hands >= k.y - 6.0 && hands <= k.y + 10.0 {
                k.y = k.y.min(hands - 4.0);
                if k.y <= 90.0 {
                    k.y = 82.0;
                    k.locked = true;
                    locked = Some((k.x, k.y));
                }
            }
        }
        if let Some((x, y)) = locked {
            self.add_score(200);
            self.popup(x, y + 16.0, 200);
            self.sfx(SfxKind::KeyLock);
        }
        if !self.chain_keys.is_empty() && self.chain_keys.iter().all(|k| k.locked) && self.mode == GameMode::Playing {
            let b = self.bonus + 1000;
            self.add_score(b);
            self.mode = GameMode::VictoryRescue;
            self.state_timer = 0;
            self.audio.stop_all();
            self.sfx(SfxKind::VictoryRescue);
        }
    }

    fn spawn(&mut self) {
        if self.enemy_spawn_timer > 0 {
            self.enemy_spawn_timer -= 1;
            return;
        }
        let level = u32::from(self.cur_player().level);
        self.enemy_spawn_timer = 190u32.saturating_sub(level * 20).max(90);
        if self.enemies.len() >= (3 + level as usize).min(6) {
            return;
        }
        let r = self.next_rand();
        match self.stage {
            StageKind::Vines1 | StageKind::Chains4 => {
                // Mario releases snapjaws beside himself.
                self.mario_whip_timer = 30;
                let kind = if r % 4 == 0 { EnemyKind::BlueSnapjaw } else { EnemyKind::RedSnapjaw };
                let mut e = Enemy::new(kind, self.mario_x + 20.0, self.mario_y);
                e.vx = if kind == EnemyKind::RedSnapjaw { RED_WALK } else { BLUE_SPEED };
                self.enemies.push(e);
            }
            StageKind::Springboard2 => {
                let mut e = Enemy::new(EnemyKind::Nitpicker, 216.0, 96.0 + (r % 3) as f32 * 36.0);
                e.vx = -BIRD_SPEED;
                e.egg_timer = 90 + r % 90;
                self.enemies.push(e);
            }
            StageKind::Hideout3 => {
                let kind = if r % 2 == 0 { EnemyKind::SparkRed } else { EnemyKind::SparkBlue };
                self.spawn_spark((r >> 3) as usize % 6, kind);
            }
        }
    }

    fn update_snapjaw(&mut self, e: &mut Enemy) {
        let red = e.kind == EnemyKind::RedSnapjaw;
        if e.on_vine {
            let v = self.vines[e.vine_idx];
            e.y += e.vy;
            if e.vy > 0.0 && e.y >= v.y_bot {
                if red && self.stage == StageKind::Vines1 || red && self.next_rand() % 2 == 0 {
                    e.vy = -RED_UP;
                } else {
                    e.alive = false;
                }
            } else if e.vy < 0.0 && e.y <= v.y_top + 16.0 {
                e.vy = RED_DOWN;
            }
            return;
        }
        e.x += e.vx;
        if let Some(i) = (0..self.vines.len()).find(|&i| {
            let v = self.vines[i];
            (e.x - v.x).abs() <= e.vx.abs() / 2.0 && e.y >= v.y_top - 8.0 && e.y < v.y_bot - 24.0
        }) {
            if self.next_rand() % 4 == 0 {
                e.on_vine = true;
                e.vine_idx = i;
                e.x = self.vines[i].x;
                e.vy = if red { RED_DOWN } else { BLUE_SPEED };
                return;
            }
        }
        let ahead = e.x + e.vx.signum() * 6.0;
        if let Some(sy) = self.find_support_y(ahead, e.y - 9.0, e.y + 9.0) {
            e.y = sy;
        } else {
            e.vx = -e.vx;
        }
        if e.x < 6.0 || e.x > SCREEN_WIDTH as f32 - 6.0 {
            e.vx = -e.vx;
        }
    }

    fn update_enemies(&mut self) {
        self.spawn();
        let mut eggs = Vec::new();
        for i in 0..self.enemies.len() {
            let mut e = self.enemies[i];
            if !e.alive {
                continue;
            }
            e.anim = e.anim.wrapping_add(1);
            match e.kind {
                EnemyKind::RedSnapjaw | EnemyKind::BlueSnapjaw => self.update_snapjaw(&mut e),
                EnemyKind::Nitpicker => {
                    e.x += e.vx;
                    e.y += ((e.anim as f32) * 0.05).sin() * 0.5;
                    if e.x < 8.0 || e.x > SCREEN_WIDTH as f32 - 8.0 {
                        e.vx = -e.vx;
                        e.y = if e.y > 190.0 { 104.0 } else { e.y + 24.0 };
                    }
                    if e.egg_timer > 0 {
                        e.egg_timer -= 1;
                        if e.egg_timer == 0 {
                            e.egg_timer = 180;
                            let mut egg = Enemy::new(EnemyKind::Egg, e.x, e.y + 6.0);
                            egg.vy = 1.5;
                            eggs.push(egg);
                        }
                    }
                }
                EnemyKind::Egg => {
                    e.y += e.vy;
                    e.alive = e.y < 250.0;
                }
                EnemyKind::SparkRed | EnemyKind::SparkBlue => {
                    e.egg_timer += SPARK_SPEED as u32;
                    self.place_spark(&mut e);
                }
            }
            self.enemies[i] = e;
            if e.alive && (e.x - self.jr.x).abs() < 8.5 && ((e.y - 6.0) - (self.jr.y - 8.0)).abs() < 9.5 {
                self.trigger_death();
                return;
            }
        }
        self.enemies.extend(eggs);
        self.enemies.retain(|e| e.alive);
    }

    fn trigger_death(&mut self) {
        self.jr.alive = false;
        if self.mode != GameMode::Attract {
            self.mode = GameMode::PlayerDeath;
            self.state_timer = 0;
            self.audio.stop_all();
            self.sfx(SfxKind::Death);
        }
    }
}
