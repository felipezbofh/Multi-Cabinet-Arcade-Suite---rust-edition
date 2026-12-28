//! Native Rust arcade engine for The Simpsons (320x224 RGBA @ 60 Hz).
//! Self-contained — uses only the embedded graphics & Konami audio modules with zero external ROMs.

use super::assets::{
    blit_sprite_rgba, draw_cel_rect, draw_text, draw_text_centered, put_block, AssetCache,
};
use super::assets_audio::*;
use super::assets_bg::*;
use super::assets_spr::{ENEMY_SPRITE_BASE, PLAYER_SPRITE_STRIDE};
use super::audio::SoundEngine;

pub const SCREEN_WIDTH: usize = 320;
pub const SCREEN_HEIGHT: usize = 224;
pub const STAGE_WIDTH: f32 = 960.0;
pub const LANE_Y_MIN: f32 = 158.0;
pub const LANE_Y_MAX: f32 = 214.0;
pub const MAX_PLAYER_HP: i32 = 100;

#[derive(Clone, Copy, Debug)]
pub struct CharacterInfo {
    pub id: usize,
    pub name: &'static str,
    pub weapon_name: &'static str,
    pub accent_rgb: (u8, u8, u8),
    pub speed: f32,
    pub attack_range: f32,
    pub power: i32,
    pub voice_sfx: usize,
}

/// Exact Character Select order from the 1991 Konami arcade cabinet: Marge, Homer, Bart, Lisa.
pub const CHARACTERS: [CharacterInfo; 4] = [
    CharacterInfo {
        id: 0,
        name: "MARGE",
        weapon_name: "VACUUM CLEANER",
        accent_rgb: (235, 60, 75),
        speed: 1.95,
        attack_range: 42.0,
        power: 16,
        voice_sfx: SFX_VOX_MARGE,
    },
    CharacterInfo {
        id: 1,
        name: "HOMER",
        weapon_name: "POWER PUNCH",
        accent_rgb: (65, 130, 245),
        speed: 1.90,
        attack_range: 34.0,
        power: 20,
        voice_sfx: SFX_VOX_HOMER,
    },
    CharacterInfo {
        id: 2,
        name: "BART",
        weapon_name: "SKATEBOARD",
        accent_rgb: (55, 205, 85),
        speed: 2.15,
        attack_range: 38.0,
        power: 15,
        voice_sfx: SFX_VOX_BART,
    },
    CharacterInfo {
        id: 3,
        name: "LISA",
        weapon_name: "JUMP ROPE",
        accent_rgb: (245, 165, 45),
        speed: 2.10,
        attack_range: 40.0,
        power: 15,
        voice_sfx: SFX_VOX_LISA,
    },
];

pub const STAGE_NAMES: [&str; 4] = [
    "DOWNTOWN SPRINGFIELD",
    "KRUSTYLAND CARNIVAL",
    "SPRINGFIELD CEMETERY",
    "BURNS NUCLEAR PLANT",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerPad {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub attack: bool,
    pub jump: bool,
    pub special: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub p1: PlayerPad,
    pub p2: PlayerPad,
    pub start1: bool,
    pub start2: bool,
    pub coin1: bool,
    pub coin2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Attract,
    CharSelect,
    IntroCutscene,
    StageIntro,
    Playing,
    StageClear,
    Continue,
    VictoryEnding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerAction {
    Idle,
    Walk,
    Attack1,
    Attack2,
    Special,
    Jump,
    JumpKick,
    Hurt,
    Knockdown,
}

#[derive(Clone, Debug)]
pub struct PlayerEntity {
    pub active: bool,
    pub char_id: usize,
    pub x: f32,
    pub y: f32,
    pub z: f32, // height above ground (>= 0)
    pub vz: f32,
    pub vx: f32,
    pub facing_right: bool,
    pub hp: i32,
    pub lives: u8,
    pub score: u32,
    pub action: PlayerAction,
    pub action_timer: u16,
    pub combo_step: u8,
    pub hit_applied: bool,
    pub invuln_timer: u16,
    pub anim_tick: u32,
    pub prev_pad: PlayerPad,
}

impl PlayerEntity {
    pub fn new(active: bool, char_id: usize, x: f32, y: f32) -> Self {
        Self {
            active,
            char_id: char_id % 4,
            x,
            y,
            z: 0.0,
            vz: 0.0,
            vx: 0.0,
            facing_right: true,
            hp: MAX_PLAYER_HP,
            lives: 3,
            score: 0,
            action: PlayerAction::Idle,
            action_timer: 0,
            combo_step: 0,
            hit_applied: false,
            invuln_timer: 0,
            anim_tick: 0,
            prev_pad: PlayerPad::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    PurpleThug,
    BigBruiser,
    Smithers,
    BurnsMech,
}

#[derive(Clone, Debug)]
pub struct EnemyEntity {
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vz: f32,
    pub vx: f32,
    pub facing_right: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub attack_timer: u16,
    pub hurt_timer: u16,
    pub ai_cd: u16,
    pub anim_tick: u32,
    pub alive: bool,
}

impl EnemyEntity {
    pub fn new(kind: EnemyKind, x: f32, y: f32) -> Self {
        let hp = match kind {
            EnemyKind::PurpleThug => 36,
            EnemyKind::BigBruiser => 64,
            EnemyKind::Smithers => 110,
            EnemyKind::BurnsMech => 180,
        };
        Self {
            kind,
            x,
            y,
            z: 0.0,
            vz: 0.0,
            vx: 0.0,
            facing_right: false,
            hp,
            max_hp: hp,
            attack_timer: 0,
            hurt_timer: 0,
            ai_cd: 28,
            anim_tick: 0,
            alive: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupKind {
    Donut,
    KrustyBurger,
}

#[derive(Clone, Debug)]
pub struct PickupEntity {
    pub kind: PickupKind,
    pub x: f32,
    pub y: f32,
    pub timer: u16,
}

#[derive(Clone, Debug)]
struct HitSpark {
    x: f32,
    y: f32,
    timer: u8,
    big: bool,
}

/// Frame durations for each of the 4 authentic attract-mode phases:
/// 0 = Clean Title Screen, 1 = Springfield Profile Showcase, 2 = Live Demo Fight, 3 = TV Score Ranking.
const ATTRACT_PHASE_DURATIONS: [u16; 4] = [210, 360, 420, 210];

pub struct SimpsonsGame {
    pub mode: GameMode,
    pub free_play: bool,
    pub credits: u8,
    pub frame_count: u64,
    pub state_timer: u16,
    pub attract_phase: u8,
    pub attract_cycle: usize,

    pub p1_cursor: usize,
    pub p2_cursor: usize,
    pub p1_joined: bool,
    pub p2_joined: bool,
    pub p1_locked: bool,
    pub p2_locked: bool,
    pub select_cd: [u8; 2],

    pub stage_idx: usize,
    pub wave_idx: usize,
    pub camera_x: f32,
    pub camera_lock_x: f32,
    pub go_arrow_timer: u16,
    pub shake_timer: u8,

    pub players: [PlayerEntity; 2],
    pub enemies: Vec<EnemyEntity>,
    pub pickups: Vec<PickupEntity>,
    sparks: Vec<HitSpark>,

    pub high_score: u32,
    pub framebuffer: Vec<u8>,
    pub audio_samples: Vec<f32>,
    pub sound: SoundEngine,
    pub assets: AssetCache,

    prev_inputs: GameInputs,
    rng_state: u64,
}

impl SimpsonsGame {
    pub fn new(free_play: bool) -> Self {
        let mut game = Self {
            mode: GameMode::Attract,
            free_play,
            credits: 0,
            frame_count: 0,
            state_timer: 0,
            attract_phase: 0,
            attract_cycle: 0,
            p1_cursor: 1, // Homer
            p2_cursor: 2, // Bart
            p1_joined: true,
            p2_joined: false,
            p1_locked: false,
            p2_locked: false,
            select_cd: [0, 0],
            stage_idx: 0,
            wave_idx: 0,
            camera_x: 0.0,
            camera_lock_x: 160.0,
            go_arrow_timer: 0,
            shake_timer: 0,
            players: [
                PlayerEntity::new(true, 1, 70.0, 186.0),
                PlayerEntity::new(false, 2, 110.0, 198.0),
            ],
            enemies: Vec::new(),
            pickups: Vec::new(),
            sparks: Vec::new(),
            high_score: 108_000,
            framebuffer: vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            audio_samples: Vec::with_capacity(735),
            sound: SoundEngine::new(),
            assets: AssetCache::new(),
            prev_inputs: GameInputs::default(),
            rng_state: 0x5349_4d50_5331_9910,
        };
        game.render();
        game
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.state_timer = 0;
        self.attract_phase = 0;
        self.p1_locked = false;
        self.p2_locked = false;
        self.enemies.clear();
        self.pickups.clear();
        self.sparks.clear();
        self.sound.stop_all();
        self.render();
    }

    fn next_rand(&mut self) -> u32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.rng_state >> 32) as u32
    }

    fn can_spend_credit(&self, n: u8) -> bool {
        self.free_play || self.credits >= n
    }

    fn spend_credit(&mut self, n: u8) {
        if !self.free_play {
            self.credits = self.credits.saturating_sub(n);
        }
    }

    pub fn start_char_select(&mut self, two_player: bool) {
        self.mode = GameMode::CharSelect;
        self.state_timer = 0;
        self.p1_joined = true;
        self.p2_joined = two_player;
        self.p1_locked = false;
        self.p2_locked = false;
        self.select_cd = [10, 10];
        self.sound.play_sfx(SFX_START);
        self.sound.play_music(SFX_MUS_SELECT, true);
    }

    pub fn start_stage(&mut self, stage_idx: usize) {
        self.stage_idx = stage_idx % STAGE_NAMES.len();
        self.wave_idx = 0;
        self.camera_x = 0.0;
        self.camera_lock_x = 0.0;
        self.go_arrow_timer = 0;
        self.enemies.clear();
        self.pickups.clear();
        self.sparks.clear();

        for i in 0..2 {
            if self.players[i].active {
                self.players[i].x = if i == 0 { 64.0 } else { 96.0 };
                self.players[i].y = if i == 0 { 182.0 } else { 200.0 };
                self.players[i].z = 0.0;
                self.players[i].vz = 0.0;
                self.players[i].vx = 0.0;
                self.players[i].facing_right = true;
                self.players[i].hp = MAX_PLAYER_HP;
                self.players[i].action = PlayerAction::Idle;
                self.players[i].action_timer = 0;
                self.players[i].invuln_timer = 40;
            }
        }

        self.spawn_wave(0);
        self.mode = GameMode::StageIntro;
        self.state_timer = 0;
        self.sound.play_music(SFX_MUS_STAGE1, true);
    }

    fn spawn_wave(&mut self, wave: usize) {
        self.wave_idx = wave;
        let base_x: f32 = match wave {
            0 => 220.0,
            1 => 480.0,
            _ => 760.0,
        };
        let wave_lock = (base_x - 160.0).clamp(0.0, STAGE_WIDTH - SCREEN_WIDTH as f32);
        self.camera_lock_x = wave_lock.max(self.camera_x).min(STAGE_WIDTH - SCREEN_WIDTH as f32);
        let extra = if self.players[0].active && self.players[1].active {
            1
        } else {
            0
        };

        match wave {
            0 => {
                for k in 0..(3 + extra) {
                    let ex = base_x + 40.0 + (k as f32) * 34.0;
                    let ey = LANE_Y_MIN + 12.0 + ((k * 17) % 38) as f32;
                    self.enemies
                        .push(EnemyEntity::new(EnemyKind::PurpleThug, ex, ey));
                }
            }
            1 => {
                for k in 0..(2 + extra) {
                    let ex = base_x + 30.0 + (k as f32) * 38.0;
                    let ey = LANE_Y_MIN + 10.0 + ((k * 19) % 40) as f32;
                    self.enemies
                        .push(EnemyEntity::new(EnemyKind::PurpleThug, ex, ey));
                }
                self.enemies.push(EnemyEntity::new(
                    EnemyKind::BigBruiser,
                    base_x + 125.0,
                    190.0,
                ));
            }
            _ => {
                // Stage Boss Wave!
                let boss = if self.stage_idx == 3 {
                    EnemyKind::BurnsMech
                } else {
                    EnemyKind::Smithers
                };
                self.enemies
                    .push(EnemyEntity::new(boss, base_x + 115.0, 188.0));
                self.enemies.push(EnemyEntity::new(
                    EnemyKind::PurpleThug,
                    base_x + 65.0,
                    170.0,
                ));
                if extra > 0 {
                    self.enemies.push(EnemyEntity::new(
                        EnemyKind::BigBruiser,
                        base_x + 85.0,
                        204.0,
                    ));
                }
                self.sound.play_sfx(SFX_VOX_BOSS);
            }
        }
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin_edge =
            (inputs.coin1 && !self.prev_inputs.coin1) || (inputs.coin2 && !self.prev_inputs.coin2);
        if coin_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.sound.play_sfx(SFX_COIN);
        }

        let start1_edge = inputs.start1 && !self.prev_inputs.start1;
        let start2_edge = inputs.start2 && !self.prev_inputs.start2;
        let p1_confirm = start1_edge || (inputs.p1.attack && !self.prev_inputs.p1.attack);
        let p2_confirm = start2_edge || (inputs.p2.attack && !self.prev_inputs.p2.attack);

        if self.shake_timer > 0 {
            self.shake_timer -= 1;
        }
        if self.go_arrow_timer > 0 {
            self.go_arrow_timer -= 1;
        }

        match self.mode {
            GameMode::Attract => {
                self.step_attract(start1_edge, start2_edge, p1_confirm);
            }
            GameMode::CharSelect => {
                self.step_char_select(inputs, start2_edge, p1_confirm, p2_confirm);
            }
            GameMode::IntroCutscene => {
                self.state_timer = self.state_timer.saturating_add(1);
                if self.state_timer >= 145 || (self.state_timer >= 20 && (p1_confirm || p2_confirm))
                {
                    self.start_stage(0);
                }
            }
            GameMode::StageIntro => {
                self.state_timer = self.state_timer.saturating_add(1);
                if self.state_timer >= 110 || (self.state_timer >= 20 && (p1_confirm || p2_confirm))
                {
                    self.mode = GameMode::Playing;
                    self.state_timer = 0;
                }
            }
            GameMode::Playing => {
                // Allow 2P mid-game join-in!
                if !self.players[1].active && start2_edge && self.can_spend_credit(1) {
                    self.spend_credit(1);
                    let p2_char = if self.players[0].char_id == 2 { 1 } else { 2 };
                    self.players[1] = PlayerEntity::new(
                        true,
                        p2_char,
                        (self.camera_x + 70.0).clamp(24.0, STAGE_WIDTH - 24.0),
                        196.0,
                    );
                    self.sound.play_sfx(SFX_START);
                }
                self.step_playing(inputs, false);
            }
            GameMode::StageClear => {
                self.state_timer = self.state_timer.saturating_add(1);
                if self.state_timer >= 150 || (self.state_timer >= 40 && p1_confirm) {
                    if self.stage_idx + 1 >= STAGE_NAMES.len() {
                        self.mode = GameMode::VictoryEnding;
                        self.state_timer = 0;
                        self.sound.play_sfx(SFX_VOX_CHEER);
                        self.sound.play_music(SFX_MUS_THEME, true);
                    } else {
                        self.start_stage(self.stage_idx + 1);
                    }
                }
            }
            GameMode::Continue => {
                self.state_timer = self.state_timer.saturating_add(1);
                if (p1_confirm || p2_confirm) && self.can_spend_credit(1) {
                    self.spend_credit(1);
                    for p in &mut self.players {
                        if p.active {
                            p.hp = MAX_PLAYER_HP;
                            p.lives = 3;
                            p.invuln_timer = 90;
                            p.action = PlayerAction::Idle;
                        }
                    }
                    self.mode = GameMode::Playing;
                    self.state_timer = 0;
                    self.sound.play_sfx(SFX_START);
                } else if self.state_timer >= 600 {
                    self.reset();
                }
            }
            GameMode::VictoryEnding => {
                self.state_timer = self.state_timer.saturating_add(1);
                if self.state_timer >= 360 || (self.state_timer >= 50 && p1_confirm) {
                    self.reset();
                }
            }
        }

        let best = self.players[0].score.max(self.players[1].score);
        if best > self.high_score {
            self.high_score = best;
        }

        self.prev_inputs = inputs;
        self.render();
        self.sound.render_frame(&mut self.audio_samples);
    }

    fn step_attract(&mut self, start1_edge: bool, start2_edge: bool, p1_confirm: bool) {
        if start1_edge || p1_confirm {
            if self.can_spend_credit(1) {
                self.spend_credit(1);
                self.start_char_select(false);
                return;
            }
        } else if start2_edge && self.can_spend_credit(1) {
            self.spend_credit(1);
            self.start_char_select(true);
            return;
        }

        let phase = usize::from(self.attract_phase).min(ATTRACT_PHASE_DURATIONS.len() - 1);

        if self.state_timer == 0 {
            if phase == 0 {
                self.sound.play_music(SFX_MUS_THEME, true);
            } else if phase == 2 {
                self.setup_attract_demo();
            }
        }

        if phase == 2 {
            // Live AI vs AI Demo Fight in Downtown Springfield!
            let ai_p1 = self.compute_demo_player_pad(0);
            let ai_p2 = self.compute_demo_player_pad(1);
            let demo_inputs = GameInputs {
                p1: ai_p1,
                p2: ai_p2,
                ..Default::default()
            };
            self.step_playing(demo_inputs, true);
            self.mode = GameMode::Attract;
        }

        self.state_timer = self.state_timer.saturating_add(1);
        if self.state_timer >= ATTRACT_PHASE_DURATIONS[phase] {
            self.state_timer = 0;
            self.attract_phase = (self.attract_phase + 1) % (ATTRACT_PHASE_DURATIONS.len() as u8);
            if self.attract_phase == 0 {
                self.attract_cycle = self.attract_cycle.wrapping_add(1);
            }
        }
    }

    fn setup_attract_demo(&mut self) {
        self.stage_idx = 0;
        self.wave_idx = 0;
        self.camera_x = 40.0;
        self.camera_lock_x = 320.0;
        let c0 = (self.attract_cycle * 2) % 4;
        let c1 = (c0 + 1) % 4;
        self.players = [
            PlayerEntity::new(true, c0, 105.0, 182.0),
            PlayerEntity::new(true, c1, 130.0, 202.0),
        ];
        self.enemies.clear();
        self.pickups.clear();
        self.sparks.clear();
        self.enemies
            .push(EnemyEntity::new(EnemyKind::PurpleThug, 245.0, 180.0));
        self.enemies
            .push(EnemyEntity::new(EnemyKind::PurpleThug, 285.0, 200.0));
        self.enemies
            .push(EnemyEntity::new(EnemyKind::BigBruiser, 325.0, 188.0));
        self.sound.play_music(SFX_MUS_STAGE1, true);
    }

    fn compute_demo_player_pad(&mut self, p_idx: usize) -> PlayerPad {
        let mut pad = PlayerPad::default();
        let px = self.players[p_idx].x;
        let py = self.players[p_idx].y;
        // Target nearest alive enemy
        if let Some(e) = self.enemies.iter().filter(|e| e.alive).min_by(|a, b| {
            ((a.x - px).abs() + (a.y - py).abs())
                .partial_cmp(&((b.x - px).abs() + (b.y - py).abs()))
                .unwrap()
        }) {
            let dx = e.x - px;
            let dy = e.y - py;
            if dx > 28.0 {
                pad.right = true;
            } else if dx < -28.0 {
                pad.left = true;
            }
            if dy > 10.0 {
                pad.down = true;
            } else if dy < -10.0 {
                pad.up = true;
            }
            if dx.abs() < 42.0 && dy.abs() < 18.0 && (self.frame_count % 14) < 3 {
                pad.attack = true;
            } else if dx.abs() > 55.0 && (self.next_rand() % 90) == 0 {
                pad.jump = true;
            }
        } else {
            pad.right = true;
        }
        pad
    }

    fn step_char_select(
        &mut self,
        inputs: GameInputs,
        start2_edge: bool,
        p1_confirm: bool,
        p2_confirm: bool,
    ) {
        self.state_timer = self.state_timer.saturating_add(1);
        if !self.p2_joined && start2_edge && self.can_spend_credit(1) {
            self.spend_credit(1);
            self.p2_joined = true;
            if self.p2_cursor == self.p1_cursor {
                self.p2_cursor = (self.p1_cursor + 1) % 4;
            }
            self.sound.play_sfx(SFX_START);
        }

        let pads = [inputs.p1, inputs.p2];
        for p in 0..2 {
            if p == 1 && !self.p2_joined {
                continue;
            }
            if self.select_cd[p] > 0 {
                self.select_cd[p] -= 1;
            }
            let locked = if p == 0 {
                self.p1_locked
            } else {
                self.p2_locked
            };
            if locked || self.select_cd[p] > 0 {
                continue;
            }
            let cur = if p == 0 {
                &mut self.p1_cursor
            } else {
                &mut self.p2_cursor
            };
            if pads[p].left {
                *cur = (*cur + 3) % 4;
                self.select_cd[p] = 10;
                self.sound.play_sfx(SFX_CURSOR);
            } else if pads[p].right {
                *cur = (*cur + 1) % 4;
                self.select_cd[p] = 10;
                self.sound.play_sfx(SFX_CURSOR);
            }
        }

        if !self.p1_locked && p1_confirm && self.state_timer > 10 {
            self.p1_locked = true;
            self.sound.play_sfx(CHARACTERS[self.p1_cursor].voice_sfx);
            if !self.p2_joined {
                self.state_timer = 1000;
            }
        }
        if self.p2_joined && !self.p2_locked && p2_confirm && self.state_timer > 10 {
            if self.p2_cursor == self.p1_cursor && self.p1_locked {
                self.p2_cursor = (self.p2_cursor + 1) % 4;
            }
            self.p2_locked = true;
            self.sound.play_sfx(CHARACTERS[self.p2_cursor].voice_sfx);
        }

        let ready = self.p1_locked && (!self.p2_joined || self.p2_locked);
        if ready {
            if self.state_timer < 1000 {
                self.state_timer = 1000;
            } else if self.state_timer >= 1038 {
                self.players[0] = PlayerEntity::new(true, self.p1_cursor, 64.0, 182.0);
                self.players[1] = PlayerEntity::new(self.p2_joined, self.p2_cursor, 96.0, 200.0);
                self.mode = GameMode::IntroCutscene;
                self.state_timer = 0;
            }
        }
    }

    fn step_playing(&mut self, inputs: GameInputs, is_demo: bool) {
        let pads = [inputs.p1, inputs.p2];
        for i in 0..2 {
            if self.players[i].active {
                self.step_player(i, pads[i], is_demo);
            }
        }

        // Camera smoothly scrolls right up to camera_lock_x
        let mut lead_x = 0.0f32;
        for p in &self.players {
            if p.active {
                lead_x = lead_x.max(p.x);
            }
        }
        let cam_lo = self.camera_x.min(self.camera_lock_x);
        let cam_hi = self.camera_x.max(self.camera_lock_x);
        let desired_cam = (lead_x - SCREEN_WIDTH as f32 * 0.42).clamp(cam_lo, cam_hi);
        self.camera_x += (desired_cam - self.camera_x) * 0.14;

        // Keep players inside visible camera window
        for p in &mut self.players {
            if p.active {
                p.x = p.x.clamp(
                    self.camera_x + 18.0,
                    self.camera_x + SCREEN_WIDTH as f32 - 18.0,
                );
                p.y = p.y.clamp(LANE_Y_MIN, LANE_Y_MAX);
            }
        }

        self.step_enemies(is_demo);
        self.step_pickups();

        // Update hit sparks
        self.sparks.retain_mut(|s| {
            if s.timer <= 1 {
                false
            } else {
                s.timer -= 1;
                true
            }
        });

        if is_demo {
            // Respawn thugs if demo clears them
            if !self.enemies.iter().any(|e| e.alive) {
                self.enemies.clear();
                self.enemies.push(EnemyEntity::new(
                    EnemyKind::PurpleThug,
                    self.camera_x + 280.0,
                    182.0,
                ));
                self.enemies.push(EnemyEntity::new(
                    EnemyKind::PurpleThug,
                    self.camera_x + 305.0,
                    202.0,
                ));
            }
            for p in &mut self.players {
                p.hp = p.hp.max(40);
            }
            return;
        }

        // Check wave progression & stage clear
        let alive_enemies = self.enemies.iter().filter(|e| e.alive).count();
        if alive_enemies == 0 {
            self.enemies.clear();
            if self.wave_idx < 2 {
                // Unlock camera to walk further right, show flashing GO -> arrow!
                let next_lock = match self.wave_idx {
                    0 => 320.0,
                    _ => STAGE_WIDTH - SCREEN_WIDTH as f32,
                };
                if self.camera_lock_x < next_lock {
                    self.camera_lock_x = next_lock;
                    self.go_arrow_timer = 120;
                    self.sound.play_sfx(SFX_GO_ARROW);
                }
                if self.camera_x + 20.0 >= next_lock {
                    self.spawn_wave(self.wave_idx + 1);
                }
            } else {
                // Boss defeated -> Stage Clear!
                self.mode = GameMode::StageClear;
                self.state_timer = 0;
                self.sound.play_sfx(SFX_VOX_CLEAR);
            }
        }

        // Check if all active players are out of lives -> Continue screen
        let any_alive = self
            .players
            .iter()
            .any(|p| p.active && (p.hp > 0 || p.lives > 0));
        if !any_alive {
            self.mode = GameMode::Continue;
            self.state_timer = 0;
            self.sound.play_sfx(SFX_VOX_DOH);
        }
    }

    fn step_player(&mut self, idx: usize, pad: PlayerPad, is_demo: bool) {
        let info = CHARACTERS[self.players[idx].char_id];
        let prev = self.players[idx].prev_pad;
        let atk_edge = pad.attack && !prev.attack;
        let jmp_edge = pad.jump && !prev.jump;
        let spc_edge =
            (pad.special && !prev.special) || (pad.attack && jmp_edge) || (pad.jump && atk_edge);
        self.players[idx].prev_pad = pad;

        self.players[idx].anim_tick = self.players[idx].anim_tick.wrapping_add(1);
        if self.players[idx].invuln_timer > 0 {
            self.players[idx].invuln_timer -= 1;
        }

        // Vertical jump physics
        if self.players[idx].z > 0.0 || self.players[idx].vz > 0.0 {
            self.players[idx].z += self.players[idx].vz;
            self.players[idx].vz -= 0.235;
            self.players[idx].x += self.players[idx].vx;
            if self.players[idx].z <= 0.0 {
                self.players[idx].z = 0.0;
                self.players[idx].vz = 0.0;
                self.players[idx].vx = 0.0;
                if matches!(
                    self.players[idx].action,
                    PlayerAction::Jump | PlayerAction::JumpKick
                ) {
                    self.players[idx].action = PlayerAction::Idle;
                    self.players[idx].action_timer = 0;
                }
            }
        }

        if self.players[idx].action_timer > 0 {
            self.players[idx].action_timer -= 1;
            let act = self.players[idx].action;

            // Allow Jump Kick mid-air!
            if act == PlayerAction::Jump && self.players[idx].z > 4.0 && atk_edge {
                self.players[idx].action = PlayerAction::JumpKick;
                self.players[idx].action_timer = 18;
                self.players[idx].hit_applied = false;
                self.sound.play_sfx(SFX_SWING);
            }

            // Apply melee hit during active frames
            if matches!(
                act,
                PlayerAction::Attack1
                    | PlayerAction::Attack2
                    | PlayerAction::Special
                    | PlayerAction::JumpKick
            ) && !self.players[idx].hit_applied
                && self.players[idx].action_timer <= 11
            {
                self.players[idx].hit_applied = true;
                self.resolve_player_attack(idx, act);
            }

            if self.players[idx].action_timer == 0 && self.players[idx].z <= 0.0 {
                if act == PlayerAction::Knockdown && self.players[idx].hp <= 0 && !is_demo {
                    if self.players[idx].lives > 1 {
                        self.players[idx].lives -= 1;
                        self.players[idx].hp = MAX_PLAYER_HP;
                        self.players[idx].invuln_timer = 110;
                        self.players[idx].action = PlayerAction::Idle;
                    } else {
                        self.players[idx].lives = 0;
                    }
                } else {
                    self.players[idx].action = PlayerAction::Idle;
                }
            }
            return;
        }

        if self.players[idx].z > 0.0 {
            if atk_edge {
                self.players[idx].action = PlayerAction::JumpKick;
                self.players[idx].action_timer = 18;
                self.players[idx].hit_applied = false;
                self.sound.play_sfx(SFX_SWING);
            }
            return;
        }

        // Desperation Special Spin Attack (costs 6 HP if > 10 HP, hits all nearby enemies!)
        if spc_edge {
            self.players[idx].action = PlayerAction::Special;
            self.players[idx].action_timer = 22;
            self.players[idx].hit_applied = false;
            if self.players[idx].hp > 12 {
                self.players[idx].hp -= 6;
            }
            self.sound.play_sfx(SFX_SWING);
            return;
        }

        // Jump
        if jmp_edge {
            let dx = f32::from(i8::from(pad.right) - i8::from(pad.left));
            self.players[idx].vz = 3.85;
            self.players[idx].z = 1.0;
            self.players[idx].vx = dx * info.speed * 1.1;
            self.players[idx].action = PlayerAction::Jump;
            self.players[idx].action_timer = 28;
            self.sound.play_sfx(SFX_JUMP);
            return;
        }

        // Ground Combo Attack
        if atk_edge {
            self.players[idx].combo_step = (self.players[idx].combo_step + 1) % 3;
            let act = if self.players[idx].combo_step == 2 {
                PlayerAction::Attack2
            } else {
                PlayerAction::Attack1
            };
            self.players[idx].action = act;
            self.players[idx].action_timer = if act == PlayerAction::Attack2 { 18 } else { 13 };
            self.players[idx].hit_applied = false;
            self.sound.play_sfx(SFX_SWING);
            return;
        }

        // 8-way Beat-'Em-Up Walk
        let dx = f32::from(i8::from(pad.right) - i8::from(pad.left));
        let dy = f32::from(i8::from(pad.down) - i8::from(pad.up));
        if dx != 0.0 || dy != 0.0 {
            if dx > 0.0 {
                self.players[idx].facing_right = true;
            } else if dx < 0.0 {
                self.players[idx].facing_right = false;
            }
            self.players[idx].x += dx * info.speed;
            self.players[idx].y += dy * (info.speed * 0.61);
            self.players[idx].action = PlayerAction::Walk;
        } else {
            self.players[idx].action = PlayerAction::Idle;
        }
    }

    fn resolve_player_attack(&mut self, p_idx: usize, act: PlayerAction) {
        let info = CHARACTERS[self.players[p_idx].char_id];
        let px = self.players[p_idx].x;
        let py = self.players[p_idx].y;
        let facing = self.players[p_idx].facing_right;
        let is_special = act == PlayerAction::Special;
        let is_heavy = matches!(
            act,
            PlayerAction::Attack2 | PlayerAction::JumpKick | PlayerAction::Special
        );
        let dmg = match act {
            PlayerAction::Attack1 => info.power,
            PlayerAction::Attack2 => info.power + 8,
            PlayerAction::JumpKick => info.power + 6,
            PlayerAction::Special => info.power + 14,
            _ => info.power,
        };
        let range_x = if is_special {
            info.attack_range + 18.0
        } else {
            info.attack_range
        };

        let mut hit_any = false;
        let mut drops: Vec<(f32, f32)> = Vec::new();
        for e in &mut self.enemies {
            if !e.alive {
                continue;
            }
            let dx = e.x - px;
            let dy = (e.y - py).abs();
            let in_reach = if is_special {
                dx.abs() <= range_x
            } else {
                (facing && dx >= -10.0 && dx <= range_x)
                    || (!facing && dx <= 10.0 && -dx <= range_x)
            };
            if in_reach && dy <= 20.0 {
                hit_any = true;
                e.hp = (e.hp - dmg).max(0);
                e.hurt_timer = if is_heavy { 24 } else { 14 };
                e.vx = if dx >= 0.0 {
                    if is_heavy {
                        3.2
                    } else {
                        1.4
                    }
                } else if is_heavy {
                    -3.2
                } else {
                    -1.4
                };
                if is_heavy {
                    e.vz = 3.2;
                    e.z = e.z.max(1.0);
                }
                self.sparks.push(HitSpark {
                    x: e.x,
                    y: e.y - 26.0 - e.z,
                    timer: 10,
                    big: is_heavy,
                });
                self.players[p_idx].score += if e.hp == 0 { 500 } else { 100 };
                if e.hp == 0 {
                    e.alive = false;
                    drops.push((e.x, e.y));
                }
            }
        }

        if hit_any {
            self.sound.play_sfx(if is_heavy {
                SFX_HIT_HEAVY
            } else {
                SFX_HIT_LIGHT
            });
        }
        for (dx, dy) in drops {
            self.sound.play_sfx(SFX_KO);
            if (self.next_rand() % 3) == 0 {
                let kind = if (self.next_rand() & 1) == 0 {
                    PickupKind::Donut
                } else {
                    PickupKind::KrustyBurger
                };
                self.pickups.push(PickupEntity {
                    kind,
                    x: dx,
                    y: dy,
                    timer: 420,
                });
            }
        }
    }

    fn step_enemies(&mut self, is_demo: bool) {
        let targets: Vec<(usize, f32, f32)> = self
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.active && p.hp > 0)
            .map(|(i, p)| (i, p.x, p.y))
            .collect();

        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive {
                continue;
            }
            self.enemies[i].anim_tick = self.enemies[i].anim_tick.wrapping_add(1);

            if self.enemies[i].z > 0.0 || self.enemies[i].vz > 0.0 {
                self.enemies[i].z += self.enemies[i].vz;
                self.enemies[i].vz -= 0.24;
                self.enemies[i].x =
                    (self.enemies[i].x + self.enemies[i].vx).clamp(16.0, STAGE_WIDTH - 16.0);
                if self.enemies[i].z <= 0.0 {
                    self.enemies[i].z = 0.0;
                    self.enemies[i].vz = 0.0;
                    self.enemies[i].vx = 0.0;
                }
            }

            if self.enemies[i].hurt_timer > 0 {
                self.enemies[i].hurt_timer -= 1;
                continue;
            }
            if self.enemies[i].attack_timer > 0 {
                self.enemies[i].attack_timer -= 1;
                continue;
            }
            if self.enemies[i].ai_cd > 0 {
                self.enemies[i].ai_cd -= 1;
            }

            if targets.is_empty() {
                continue;
            }
            let ex = self.enemies[i].x;
            let ey = self.enemies[i].y;
            let &(t_idx, tx, ty) = targets
                .iter()
                .min_by(|a, b| {
                    ((a.1 - ex).abs() + (a.2 - ey).abs())
                        .partial_cmp(&((b.1 - ex).abs() + (b.2 - ey).abs()))
                        .unwrap()
                })
                .unwrap();

            let dx = tx - ex;
            let dy = ty - ey;
            self.enemies[i].facing_right = dx >= 0.0;

            let speed = match self.enemies[i].kind {
                EnemyKind::PurpleThug => 1.05,
                EnemyKind::BigBruiser => 0.88,
                EnemyKind::Smithers => 1.25,
                EnemyKind::BurnsMech => 0.95,
            };

            if dx.abs() < 32.0 && dy.abs() < 14.0 && self.enemies[i].ai_cd == 0 {
                self.enemies[i].attack_timer = 18;
                self.enemies[i].ai_cd = if is_demo { 48 } else { 38 };
                if self.players[t_idx].invuln_timer == 0 && self.players[t_idx].z < 12.0 {
                    let dmg = match self.enemies[i].kind {
                        EnemyKind::PurpleThug => 9,
                        EnemyKind::BigBruiser => 14,
                        EnemyKind::Smithers => 15,
                        EnemyKind::BurnsMech => 20,
                    };
                    self.players[t_idx].hp = (self.players[t_idx].hp - dmg).max(0);
                    self.players[t_idx].invuln_timer = 34;
                    self.players[t_idx].action = if self.players[t_idx].hp == 0 {
                        PlayerAction::Knockdown
                    } else {
                        PlayerAction::Hurt
                    };
                    self.players[t_idx].action_timer =
                        if self.players[t_idx].hp == 0 { 36 } else { 14 };
                    self.sparks.push(HitSpark {
                        x: self.players[t_idx].x,
                        y: self.players[t_idx].y - 26.0,
                        timer: 8,
                        big: false,
                    });
                    self.sound.play_sfx(SFX_HIT_LIGHT);
                    if self.players[t_idx].hp == 0 {
                        self.sound.play_sfx(SFX_VOX_HURT);
                    }
                }
            } else {
                if dx.abs() > 24.0 {
                    self.enemies[i].x += if dx > 0.0 { speed } else { -speed };
                }
                if dy.abs() > 5.0 {
                    self.enemies[i].y += if dy > 0.0 { speed * 0.6 } else { -speed * 0.6 };
                }
                self.enemies[i].x = self.enemies[i].x.clamp(
                    self.camera_x + 12.0,
                    self.camera_x + SCREEN_WIDTH as f32 + 24.0,
                );
                self.enemies[i].y = self.enemies[i].y.clamp(LANE_Y_MIN, LANE_Y_MAX);
            }
        }
    }

    fn step_pickups(&mut self) {
        let mut i = 0;
        while i < self.pickups.len() {
            if self.pickups[i].timer <= 1 {
                self.pickups.remove(i);
                continue;
            }
            self.pickups[i].timer -= 1;
            let pk = self.pickups[i].clone();
            let mut taken = false;
            for p in &mut self.players {
                if p.active && p.hp > 0 && (p.x - pk.x).abs() < 22.0 && (p.y - pk.y).abs() < 16.0 {
                    let heal = match pk.kind {
                        PickupKind::Donut => 25,
                        PickupKind::KrustyBurger => 45,
                    };
                    p.hp = (p.hp + heal).min(MAX_PLAYER_HP);
                    p.score += 300;
                    self.sound.play_sfx(SFX_PICKUP);
                    taken = true;
                    break;
                }
            }
            if taken {
                self.pickups.remove(i);
            } else {
                i += 1;
            }
        }
    }

    // =========================================================================
    // RENDERING (320 x 224 RGBA)
    // =========================================================================

    pub fn render(&mut self) {
        match self.mode {
            GameMode::Attract => self.render_attract(),
            GameMode::CharSelect => self.render_char_select(),
            GameMode::IntroCutscene => self.render_intro_cutscene(),
            GameMode::StageIntro => self.render_stage_intro(),
            GameMode::Playing => self.render_stage_scene(false),
            GameMode::StageClear => {
                self.render_stage_scene(false);
                self.fill_rect_alpha(44, 72, 232, 68, 12, 16, 40, 215);
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    84,
                    "STAGE CLEAR!",
                    2,
                    (255, 235, 65),
                    (245, 130, 30),
                );
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    114,
                    "BONUS +2000",
                    1,
                    (140, 255, 160),
                    (50, 200, 85),
                );
            }
            GameMode::Continue => {
                self.render_stage_scene(false);
                self.fill_rect_alpha(52, 64, 216, 92, 12, 14, 34, 225);
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    76,
                    "CONTINUE?",
                    2,
                    (255, 235, 65),
                    (240, 120, 30),
                );
                let cd = ((600 - self.state_timer.min(600)) / 60).min(9);
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    104,
                    &format!("{}", cd),
                    2,
                    (255, 255, 255),
                    (185, 200, 255),
                );
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    136,
                    if self.free_play {
                        "FREE PLAY - PRESS START"
                    } else {
                        "INSERT COIN & START"
                    },
                    1,
                    (150, 255, 160),
                    (60, 200, 80),
                );
            }
            GameMode::VictoryEnding => {
                self.blit_full_screen(BG_COUCH_GAG);
                self.fill_rect_alpha(20, 14, 280, 48, 12, 18, 48, 210);
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    22,
                    "MAGGIE IS SAVED!",
                    2,
                    (255, 235, 65),
                    (245, 135, 30),
                );
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    44,
                    "CONGRATULATIONS!",
                    1,
                    (240, 245, 255),
                    (160, 185, 230),
                );
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    206,
                    "THE SIMPSONS",
                    2,
                    (255, 235, 50),
                    (245, 140, 20),
                );
            }
        }
    }

    fn blit_full_screen(&mut self, bg_id: usize) {
        let sc = &self.assets.screens[bg_id];
        let copy_len = self.framebuffer.len().min(sc.rgba.len());
        self.framebuffer[..copy_len].copy_from_slice(&sc.rgba[..copy_len]);
    }

    fn fill_rect_alpha(&mut self, x: i32, y: i32, w: i32, h: i32, r: u8, g: u8, b: u8, a: u8) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(SCREEN_WIDTH as i32).max(0) as usize;
        let y1 = (y + h).min(SCREEN_HEIGHT as i32).max(0) as usize;
        let alpha = a as u16;
        let inv = 255 - alpha;
        for py in y0..y1 {
            let row = py * SCREEN_WIDTH;
            for px in x0..x1 {
                let di = (row + px) * 4;
                if a == 255 {
                    self.framebuffer[di] = r;
                    self.framebuffer[di + 1] = g;
                    self.framebuffer[di + 2] = b;
                    self.framebuffer[di + 3] = 255;
                } else {
                    self.framebuffer[di] =
                        ((r as u16 * alpha + self.framebuffer[di] as u16 * inv) / 255) as u8;
                    self.framebuffer[di + 1] =
                        ((g as u16 * alpha + self.framebuffer[di + 1] as u16 * inv) / 255) as u8;
                    self.framebuffer[di + 2] =
                        ((b as u16 * alpha + self.framebuffer[di + 2] as u16 * inv) / 255) as u8;
                    self.framebuffer[di + 3] = 255;
                }
            }
        }
    }

    fn render_attract(&mut self) {
        match self.attract_phase {
            0 => {
                // Phase 0: Clean THE SIMPSONS Title Screen with authentic Simpsons periwinkle sky
                // and drifting fluffy clouds (strictly zero copyright/company/year)
                self.blit_full_screen(BG_TITLE_CLEAN);
                // Replace black lower-sky void with authentic MAME Simpsons periwinkle sky (144,152,240)
                for px in self.framebuffer.chunks_exact_mut(4) {
                    if px[0] < 8 && px[1] < 8 && px[2] < 8 {
                        px[0] = 144;
                        px[1] = 152;
                        px[2] = 240;
                        px[3] = 255;
                    }
                }

                // Animated drifting fluffy clouds across middle sky
                let cx = ((self.frame_count as i32) % 380) - 60;
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    cx,
                    122,
                    48,
                    10,
                    (250, 250, 255),
                );
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    cx + 8,
                    115,
                    32,
                    9,
                    (250, 250, 255),
                );
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    cx + 14,
                    111,
                    18,
                    6,
                    (250, 250, 255),
                );
                let cx2 = ((self.frame_count as i32 + 190) % 380) - 60;
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    cx2,
                    138,
                    42,
                    9,
                    (250, 250, 255),
                );
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    cx2 + 8,
                    132,
                    24,
                    7,
                    (250, 250, 255),
                );

                if ((self.frame_count / 22) & 1) == 0 {
                    let prompt = if self.free_play {
                        "FREE PLAY - PRESS START"
                    } else if self.credits > 0 {
                        "PRESS 1P OR 2P START"
                    } else {
                        "INSERT COIN"
                    };
                    draw_text_centered(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        160,
                        156,
                        prompt,
                        1,
                        (255, 245, 110),
                        (245, 160, 30),
                    );
                }

                // Clean game title replacing year, company name, and copyright notice
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    182,
                    "THE SIMPSONS",
                    2,
                    (255, 240, 50),
                    (245, 155, 20),
                );
                if !self.free_play {
                    draw_text_centered(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        160,
                        208,
                        &format!("CREDIT {:02}", self.credits),
                        1,
                        (240, 245, 255),
                        (170, 190, 230),
                    );
                }
            }
            1 => {
                // Phase 1: Authentic Springfield Character Profile Showcase!
                let card = (self.state_timer / 60) as usize;
                let bg = match card % 6 {
                    0 => BG_SPRINGFIELD_SKYLINE,
                    1 => BG_PROFILE_BART,
                    2 => BG_PROFILE_HOMER,
                    3 => BG_PROFILE_LISA,
                    4 => BG_PROFILE_MARGE,
                    _ => BG_COUCH_GAG,
                };
                self.blit_full_screen(bg);
                if ((self.frame_count / 24) & 1) == 0 {
                    draw_text_centered(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        160,
                        210,
                        if self.free_play {
                            "FREE PLAY - PRESS START"
                        } else {
                            "INSERT COIN"
                        },
                        1,
                        (255, 245, 120),
                        (240, 150, 30),
                    );
                }
            }
            2 => {
                // Phase 2: Live AI vs AI Demo Fight in Downtown Springfield!
                self.render_stage_scene(true);
                if ((self.frame_count / 20) & 1) == 0 {
                    draw_text_centered(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        160,
                        108,
                        if self.free_play {
                            "FREE PLAY - PRESS START"
                        } else {
                            "GAME OVER"
                        },
                        1,
                        (255, 240, 90),
                        (235, 80, 40),
                    );
                }
            }
            _ => {
                // Phase 3: Iconic Simpsons TV SCORE RANKING
                self.blit_full_screen(BG_RANKING_TV);
                let mut rows: Vec<(&str, u32)> = vec![
                    ("BAT", 108_000),
                    ("HOM", 73_000),
                    ("LIS", 61_000),
                    ("MAR", 57_000),
                    ("MAG", 49_000),
                ];
                if self.high_score > 108_000 {
                    rows.insert(0, ("YOU", self.high_score));
                    rows.truncate(5);
                }
                for (i, (ini, sc)) in rows.iter().enumerate() {
                    let y = 76 + i as i32 * 20;
                    draw_text(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        84,
                        y,
                        &format!("{} {} {:06}", i + 1, ini, sc),
                        1,
                        (255, 245, 120),
                        (235, 145, 35),
                    );
                    // Cute pink frosted donut icon beside each rank!
                    draw_cel_rect(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        224,
                        y - 1,
                        9,
                        9,
                        (255, 105, 180),
                    );
                    put_block(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        227,
                        y + 2,
                        3,
                        3,
                        (140, 155, 245),
                    );
                }
                draw_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    160,
                    206,
                    "THE SIMPSONS",
                    1,
                    (255, 240, 60),
                    (240, 140, 25),
                );
            }
        }
    }

    fn render_char_select(&mut self) {
        self.blit_full_screen(BG_CHAR_SELECT);

        draw_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            160,
            7,
            "SELECT YOUR CHARACTER",
            1,
            (255, 240, 80),
            (245, 145, 25),
        );

        // Draw animated 1P / 2P hand cursors under the selected column (each column is 80px wide)
        let bob = ((self.frame_count / 6) & 1) as i32 * 2;
        let p1_cx = self.p1_cursor as i32 * 80 + 40;
        draw_cel_rect(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            p1_cx - 14,
            200 - bob,
            28,
            16,
            (255, 225, 45),
        );
        draw_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            p1_cx,
            204 - bob,
            "1P",
            1,
            (255, 255, 255),
            (220, 50, 40),
        );

        if self.p2_joined {
            let p2_cx = self.p2_cursor as i32 * 80 + 40;
            let ox = if self.p2_cursor == self.p1_cursor {
                18
            } else {
                0
            };
            draw_cel_rect(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                p2_cx - 14 + ox,
                200 - bob,
                28,
                16,
                (85, 210, 255),
            );
            draw_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                p2_cx + ox,
                204 - bob,
                "2P",
                1,
                (255, 255, 255),
                (40, 80, 230),
            );
        }
    }

    fn render_intro_cutscene(&mut self) {
        self.blit_full_screen(BG_CUTSCENE_MAGGIE);
        self.fill_rect_alpha(12, 176, 296, 38, 12, 16, 42, 220);
        draw_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            160,
            184,
            "SMITHERS KIDNAPPED MAGGIE!",
            1,
            (255, 240, 80),
            (245, 130, 30),
        );
        draw_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            160,
            198,
            "RESCUE HER ACROSS SPRINGFIELD!",
            1,
            (235, 240, 255),
            (150, 180, 235),
        );
    }

    fn render_stage_intro(&mut self) {
        self.blit_full_screen(BG_TV_STAGE);
        draw_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            160,
            62,
            &format!("STAGE {}", self.stage_idx + 1),
            2,
            (255, 240, 75),
            (240, 135, 25),
        );
        draw_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            160,
            96,
            STAGE_NAMES[self.stage_idx % STAGE_NAMES.len()],
            1,
            (240, 245, 255),
            (160, 195, 245),
        );
    }

    fn render_stage_scene(&mut self, is_demo: bool) {
        let st = &self.assets.screens[BG_STAGE1_STREET];
        let shake_x = if self.shake_timer > 0 {
            ((self.frame_count as i32 * 5) % 5) - 2
        } else {
            0
        };
        let shake_y = if self.shake_timer > 0 {
            ((self.frame_count as i32 * 7) % 5) - 2
        } else {
            0
        };
        let cam_x = (self.camera_x as i32 + shake_x)
            .clamp(0, (st.width as i32 - SCREEN_WIDTH as i32).max(0));

        // Copy visible 320x224 slice of the 960x224 Downtown Springfield panorama,
        // applying authentic stage atmosphere tint for Stages 2..4!
        let tint: (i32, i32, i32) = match self.stage_idx {
            0 => (0, 0, 0),      // Stage 1: Sunny Downtown Springfield
            1 => (18, -18, 28),  // Stage 2: Krustyland Carnival Sunset
            2 => (-45, -38, 12), // Stage 3: Springfield Cemetery Night
            _ => (-20, 22, -26), // Stage 4: Burns Nuclear Plant Glow
        };
        for y in 0..SCREEN_HEIGHT {
            let sy = (y as i32 + shake_y).clamp(0, st.height as i32 - 1) as usize;
            let src_row = (sy * st.width + cam_x as usize) * 4;
            let dst_row = y * SCREEN_WIDTH * 4;
            if tint == (0, 0, 0) {
                self.framebuffer[dst_row..dst_row + SCREEN_WIDTH * 4]
                    .copy_from_slice(&st.rgba[src_row..src_row + SCREEN_WIDTH * 4]);
            } else {
                for x in 0..SCREEN_WIDTH {
                    let si = src_row + x * 4;
                    let di = dst_row + x * 4;
                    self.framebuffer[di] = (st.rgba[si] as i32 + tint.0).clamp(0, 255) as u8;
                    self.framebuffer[di + 1] =
                        (st.rgba[si + 1] as i32 + tint.1).clamp(0, 255) as u8;
                    self.framebuffer[di + 2] =
                        (st.rgba[si + 2] as i32 + tint.2).clamp(0, 255) as u8;
                    self.framebuffer[di + 3] = 255;
                }
            }
        }

        // Depth-sort all entities (pickups, enemies, players) by ground Y coordinate!
        enum DrawItem {
            Pickup(usize, f32),
            Enemy(usize, f32),
            Player(usize, f32),
        }
        let mut order: Vec<DrawItem> = Vec::with_capacity(16);
        for (i, pk) in self.pickups.iter().enumerate() {
            order.push(DrawItem::Pickup(i, pk.y));
        }
        for (i, e) in self.enemies.iter().enumerate() {
            if e.alive {
                order.push(DrawItem::Enemy(i, e.y));
            }
        }
        for (i, p) in self.players.iter().enumerate() {
            if p.active && (p.hp > 0 || p.action == PlayerAction::Knockdown) {
                order.push(DrawItem::Player(i, p.y));
            }
        }
        order.sort_by(|a, b| {
            let ya = match *a {
                DrawItem::Pickup(_, y) | DrawItem::Enemy(_, y) | DrawItem::Player(_, y) => y,
            };
            let yb = match *b {
                DrawItem::Pickup(_, y) | DrawItem::Enemy(_, y) | DrawItem::Player(_, y) => y,
            };
            ya.partial_cmp(&yb).unwrap()
        });

        for item in order {
            match item {
                DrawItem::Pickup(i, _) => self.draw_pickup(i, cam_x),
                DrawItem::Enemy(i, _) => self.draw_enemy(i, cam_x),
                DrawItem::Player(i, _) => self.draw_player(i, cam_x),
            }
        }

        // Hit sparks
        for s in &self.sparks {
            let sx = s.x as i32 - cam_x;
            let sy = s.y as i32;
            let r = if s.big { 11 } else { 7 };
            put_block(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                sx - r,
                sy - 2,
                r * 2,
                4,
                (255, 240, 70),
            );
            put_block(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                sx - 2,
                sy - r,
                4,
                r * 2,
                (255, 110, 40),
            );
            put_block(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                sx - 3,
                sy - 3,
                6,
                6,
                (255, 255, 255),
            );
        }

        // Flashing GO -> arrow when a wave clears!
        if self.go_arrow_timer > 0 && ((self.frame_count / 8) & 1) == 0 {
            draw_cel_rect(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                248,
                52,
                56,
                22,
                (255, 225, 45),
            );
            draw_text(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                256,
                59,
                "GO >>",
                1,
                (230, 35, 35),
                (170, 15, 15),
            );
        }

        self.render_hud(is_demo);
    }

    fn draw_pickup(&mut self, idx: usize, cam_x: i32) {
        let (kind, sx, sy) = {
            let pk = &self.pickups[idx];
            (pk.kind, pk.x as i32 - cam_x, pk.y as i32)
        };
        self.fill_rect_alpha(sx - 8, sy - 2, 16, 4, 0, 0, 0, 110);
        match kind {
            PickupKind::Donut => {
                draw_cel_rect(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    sx - 6,
                    sy - 11,
                    12,
                    10,
                    (255, 110, 185),
                );
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    sx - 2,
                    sy - 8,
                    4,
                    4,
                    (176, 176, 184),
                );
            }
            PickupKind::KrustyBurger => {
                draw_cel_rect(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    sx - 7,
                    sy - 11,
                    14,
                    4,
                    (235, 175, 70),
                );
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    sx - 7,
                    sy - 7,
                    14,
                    3,
                    (125, 55, 25),
                );
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    sx - 7,
                    sy - 4,
                    14,
                    3,
                    (235, 175, 70),
                );
            }
        }
    }

    fn draw_player(&mut self, idx: usize, cam_x: i32) {
        let (char_id, sx, ground_y, sy, flip_x, frame_offset, flash, skip) = {
            let p = &self.players[idx];
            // Only blink during brief post-knockdown recovery (never invisible on clean stage start!)
            let skip = p.invuln_timer > 0 && p.invuln_timer <= 45 && (p.invuln_timer & 2) != 0;
            let sx = p.x as i32 - cam_x;
            let ground_y = p.y as i32;
            let sy = ground_y - p.z as i32;
            let flip_x = !p.facing_right;
            let frame_offset = match p.action {
                PlayerAction::Idle => 0,
                PlayerAction::Walk => 1 + (((p.anim_tick / 8) as usize) % 2),
                PlayerAction::Attack1 => 3,
                PlayerAction::Attack2 | PlayerAction::Special => 4,
                PlayerAction::Jump | PlayerAction::JumpKick => 5,
                PlayerAction::Hurt | PlayerAction::Knockdown => 0,
            };
            let flash = matches!(p.action, PlayerAction::Hurt | PlayerAction::Knockdown)
                && (p.action_timer & 2) != 0;
            (
                p.char_id,
                sx,
                ground_y,
                sy,
                flip_x,
                frame_offset,
                flash,
                skip,
            )
        };
        if skip {
            return;
        }

        // Ground shadow
        self.fill_rect_alpha(sx - 14, ground_y - 3, 28, 6, 0, 0, 0, 110);

        let spr_id = (char_id % 4) * PLAYER_SPRITE_STRIDE + frame_offset;
        // Sprites 7 (Homer Walk1), 12/14 (Bart Idle/Walk2), and 18/20/22 (Lisa Idle/Walk2/Atk2)
        // are naturally left-facing in assets_spr.rs; normalize all sprites to right-facing base.
        let normalized_flip_x = flip_x ^ matches!(spr_id, 7 | 12 | 14 | 18 | 20 | 22);
        let spr = &self.assets.sprites[spr_id];
        blit_sprite_rgba(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            spr,
            sx,
            sy,
            normalized_flip_x,
            flash,
            (0, 0, 0),
        );
    }

    fn draw_enemy(&mut self, idx: usize, cam_x: i32) {
        let (kind, sx, ground_y, sy, flip_x, flash, frame_offset, hp, max_hp) = {
            let e = &self.enemies[idx];
            let sx = e.x as i32 - cam_x;
            let ground_y = e.y as i32;
            let sy = ground_y - e.z as i32;
            let flip_x = !e.facing_right;
            let flash = e.hurt_timer > 0 && (e.hurt_timer & 2) != 0;
            let frame_offset = if e.hurt_timer > 0 {
                3 // Authentic Konami dizzy-stars hurt pose!
            } else if e.attack_timer > 0 {
                2 // Attack lunge
            } else if matches!(e.kind, EnemyKind::Smithers | EnemyKind::BurnsMech)
                && (e.anim_tick % 60) < 12
            {
                4 // Boss taunt
            } else {
                ((e.anim_tick / 10) as usize) % 2 // Walk1 / Walk2
            };
            (
                e.kind,
                sx,
                ground_y,
                sy,
                flip_x,
                flash,
                frame_offset,
                e.hp,
                e.max_hp,
            )
        };

        self.fill_rect_alpha(sx - 13, ground_y - 3, 26, 6, 0, 0, 0, 110);

        let tint: (i16, i16, i16) = match kind {
            EnemyKind::PurpleThug => (0, 0, 0),
            EnemyKind::BigBruiser => (45, -25, -25), // Crimson Bruiser
            EnemyKind::Smithers => (-35, 35, -25),   // Green-suit Smithers
            EnemyKind::BurnsMech => (-15, 20, 45),   // Steel-blue Burns Boss
        };

        let spr = &self.assets.sprites[ENEMY_SPRITE_BASE + frame_offset];
        let sh = spr.height as i32;
        blit_sprite_rgba(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            spr,
            sx,
            sy,
            flip_x,
            flash,
            tint,
        );

        // Boss health bar above Smithers / Burns Mech!
        if matches!(kind, EnemyKind::Smithers | EnemyKind::BurnsMech) {
            let bw = 38;
            let fill = ((hp as f32 / max_hp as f32) * bw as f32) as i32;
            put_block(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                sx - bw / 2 - 1,
                sy - sh - 10,
                bw + 2,
                6,
                (20, 20, 28),
            );
            put_block(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                sx - bw / 2,
                sy - sh - 9,
                fill.max(0),
                4,
                (245, 60, 55),
            );
        }
    }

    fn render_hud(&mut self, is_demo: bool) {
        // Authentic top-left P1 HUD (portrait color badge + pink/cyan life bar + lives + score)
        for slot in 0..2 {
            let base_x = if slot == 0 { 8 } else { 174 };
            let p = &self.players[slot];
            if !p.active {
                if slot == 1 && !is_demo {
                    self.fill_rect_alpha(base_x, 4, 138, 18, 22, 34, 96, 215);
                    let lbl = if self.free_play {
                        "2P FREE PLAY"
                    } else {
                        "2P INSERT COIN"
                    };
                    draw_text(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        base_x + 8,
                        10,
                        lbl,
                        1,
                        (255, 240, 80),
                        (240, 145, 30),
                    );
                }
                continue;
            }
            let info = CHARACTERS[p.char_id];
            draw_cel_rect(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                base_x,
                4,
                18,
                18,
                info.accent_rgb,
            );
            put_block(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                base_x + 4,
                7,
                10,
                10,
                (255, 218, 30),
            );

            // Pink/Cyan Konami Arcade Health Bar!
            let bar_x = base_x + 22;
            let bar_w = 72;
            put_block(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                bar_x - 1,
                5,
                bar_w + 2,
                8,
                (20, 20, 30),
            );
            put_block(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                bar_x,
                6,
                bar_w,
                6,
                (75, 20, 45),
            );
            let fill = ((p.hp.max(0) as f32 / MAX_PLAYER_HP as f32) * bar_w as f32) as i32;
            if fill > 0 {
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    bar_x,
                    6,
                    fill,
                    6,
                    (255, 75, 195),
                );
                put_block(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    bar_x,
                    6,
                    fill,
                    2,
                    (125, 240, 255),
                );
            }

            // Character name, lives & score
            draw_text(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                bar_x,
                15,
                &format!("{} {:05}", info.name, p.score.min(99999)),
                1,
                (255, 245, 130),
                (235, 160, 40),
            );
            draw_text(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                bar_x + bar_w + 5,
                6,
                &format!("L{}", p.lives),
                1,
                (140, 255, 165),
                (45, 195, 75),
            );
        }
    }
}
