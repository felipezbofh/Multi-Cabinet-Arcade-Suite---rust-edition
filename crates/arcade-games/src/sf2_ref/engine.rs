#![allow(dead_code, unused_imports, clippy::all)]
//! Native Rust arcade engine for Street Fighter II': Hyper Fighting (384x224 RGBA @ 60 Hz).
//! Self-contained — uses only the embedded Capcom CPS-1 graphics & audio modules with zero external ROMs.

use crate::sf2_ref::assets::{blit_sprite_rgba, draw_text, draw_text_centered, put_block, AssetCache};
use crate::sf2_ref::assets_audio::*;
use crate::sf2_ref::assets_bg::*;
use crate::sf2_ref::assets_spr::{FIGHTER_POSE_STRIDE, FIGHTER_SPR_BASE, PORTRAIT_BASE};
use crate::sf2_ref::audio::SoundEngine;

pub const SCREEN_WIDTH: usize = 384;
pub const SCREEN_HEIGHT: usize = 224;
pub const FLOOR_Y: f32 = 208.0;
pub const MAX_HP: i32 = 176;
pub const ROUND_SECONDS: i32 = 99;

#[derive(Clone, Copy, Debug)]
pub struct FighterInfo {
    pub id: usize,
    pub name: &'static str,
    pub country: &'static str,
    pub stage_idx: usize,
    pub speed: f32,
    pub jump_vy: f32,
    pub proj_color: (u8, u8, u8),
    pub proj_sfx: usize,
    pub rush_sfx: usize,
    pub p2_tint: (i16, i16, i16),
}

/// All 12 playable fighters in exact SF2': Hyper Fighting 6x2 Character Select grid order.
pub const FIGHTERS: [FighterInfo; 12] = [
    FighterInfo { id: 0,  name: "RYU",     country: "JAPAN",    stage_idx: 0, speed: 2.8, jump_vy: -9.4, proj_color: (90, 210, 255),  proj_sfx: SFX_HADOUKEN,   rush_sfx: SFX_SHORYUKEN, p2_tint: (18, 12, -25) },
    FighterInfo { id: 1,  name: "E.HONDA", country: "JAPAN",    stage_idx: 1, speed: 2.4, jump_vy: -8.8, proj_color: (255, 200, 90),  proj_sfx: SFX_SWING_HEAVY, rush_sfx: SFX_HIT_HEAVY, p2_tint: (-20, 15, 30) },
    FighterInfo { id: 2,  name: "BLANKA",  country: "BRAZIL",   stage_idx: 2, speed: 2.9, jump_vy: -9.6, proj_color: (120, 255, 90),  proj_sfx: SFX_SWING_HEAVY, rush_sfx: SFX_TATSUMAKI, p2_tint: (35, -25, 20) },
    FighterInfo { id: 3,  name: "GUILE",   country: "U.S.A.",   stage_idx: 3, speed: 2.7, jump_vy: -9.2, proj_color: (255, 240, 80),  proj_sfx: SFX_SONIC_BOOM, rush_sfx: SFX_SHORYUKEN, p2_tint: (-25, 25, -20) },
    FighterInfo { id: 4,  name: "BALROG",  country: "U.S.A.",   stage_idx: 4, speed: 2.8, jump_vy: -9.0, proj_color: (255, 130, 50),  proj_sfx: SFX_SWING_HEAVY, rush_sfx: SFX_HIT_HEAVY, p2_tint: (-25, 10, 35) },
    FighterInfo { id: 5,  name: "VEGA",    country: "SPAIN",    stage_idx: 5, speed: 3.1, jump_vy: -9.8, proj_color: (220, 230, 255), proj_sfx: SFX_SWING_LIGHT, rush_sfx: SFX_TATSUMAKI, p2_tint: (25, -20, 25) },
    FighterInfo { id: 6,  name: "KEN",     country: "U.S.A.",   stage_idx: 0, speed: 2.9, jump_vy: -9.5, proj_color: (255, 130, 45),  proj_sfx: SFX_HADOUKEN,   rush_sfx: SFX_SHORYUKEN, p2_tint: (35, -15, -15) },
    FighterInfo { id: 7,  name: "CHUN-LI", country: "CHINA",    stage_idx: 2, speed: 3.1, jump_vy: -9.8, proj_color: (110, 225, 255), proj_sfx: SFX_HADOUKEN,   rush_sfx: SFX_TATSUMAKI, p2_tint: (25, -15, 20) },
    FighterInfo { id: 8,  name: "ZANGIEF", country: "U.S.S.R.", stage_idx: 1, speed: 2.2, jump_vy: -8.6, proj_color: (255, 110, 70),  proj_sfx: SFX_SWING_HEAVY, rush_sfx: SFX_HIT_HEAVY, p2_tint: (-15, 20, 30) },
    FighterInfo { id: 9,  name: "DHALSIM", country: "INDIA",    stage_idx: 5, speed: 2.3, jump_vy: -8.7, proj_color: (255, 120, 30),  proj_sfx: SFX_HADOUKEN,   rush_sfx: SFX_SWING_HEAVY, p2_tint: (20, 20, -25) },
    FighterInfo { id: 10, name: "SAGAT",   country: "THAILAND", stage_idx: 5, speed: 2.6, jump_vy: -9.0, proj_color: (255, 215, 70),  proj_sfx: SFX_TIGER,      rush_sfx: SFX_SHORYUKEN, p2_tint: (-20, -15, 35) },
    FighterInfo { id: 11, name: "M.BISON", country: "THAILAND", stage_idx: 4, speed: 3.0, jump_vy: -9.5, proj_color: (165, 115, 255), proj_sfx: SFX_TIGER,      rush_sfx: SFX_TATSUMAKI, p2_tint: (-25, 20, 30) },
];

pub const STAGE_NAMES: [&str; 6] = [
    "SUZAKU CASTLE - JAPAN",
    "BATHHOUSE - JAPAN",
    "AMAZON RIVER - BRAZIL",
    "AIR FORCE BASE - U.S.A.",
    "LAS VEGAS STRIP - U.S.A.",
    "ELEPHANT TEMPLE - INDIA",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FighterPad {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub lp: bool,
    pub mp: bool,
    pub hp: bool,
    pub lk: bool,
    pub mk: bool,
    pub hk: bool,
}

impl FighterPad {
    pub fn any_punch(self) -> bool {
        self.lp || self.mp || self.hp
    }
    pub fn any_kick(self) -> bool {
        self.lk || self.mk || self.hk
    }
    pub fn any_attack(self) -> bool {
        self.any_punch() || self.any_kick()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub p1: FighterPad,
    pub p2: FighterPad,
    pub start1: bool,
    pub start2: bool,
    pub coin1: bool,
    pub coin2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Attract,
    CharSelect,
    VsScreen,
    RoundIntro,
    Fighting,
    RoundOver,
    Continue,
    VictoryEnding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Idle,
    Walk,
    Crouch,
    Jump,
    BlockStand,
    BlockCrouch,
    PunchLight,
    PunchHeavy,
    KickLight,
    KickHeavy,
    CrouchKick,
    JumpAttack,
    SpecialProj,
    SpecialRush,
    HitStun,
    Knockdown,
    Victory,
}

#[derive(Clone, Debug)]
pub struct FighterState {
    pub fighter_id: usize,
    pub use_p2_tint: bool,
    pub ai_controlled: bool,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing_right: bool,
    pub hp: i32,
    pub trail_hp: f32,
    pub rounds_won: u8,
    pub action: Action,
    pub action_timer: u16,
    pub hit_applied: bool,
    pub hit_flash: u8,
    pub ai_cd: u16,
    pub anim_tick: u32,
    pub took_damage: bool,
    pub prev_pad: FighterPad,
}

impl FighterState {
    pub fn new(fighter_id: usize, x: f32, facing_right: bool, use_p2_tint: bool, ai_controlled: bool) -> Self {
        Self {
            fighter_id: fighter_id % 12,
            use_p2_tint,
            ai_controlled,
            x,
            y: FLOOR_Y,
            vx: 0.0,
            vy: 0.0,
            facing_right,
            hp: MAX_HP,
            trail_hp: MAX_HP as f32,
            rounds_won: 0,
            action: Action::Idle,
            action_timer: 0,
            hit_applied: false,
            hit_flash: 0,
            ai_cd: 16,
            anim_tick: 0,
            took_damage: false,
            prev_pad: FighterPad::default(),
        }
    }

    pub fn airborne(&self) -> bool {
        self.y < FLOOR_Y - 0.5
    }

    pub fn is_attacking(&self) -> bool {
        matches!(
            self.action,
            Action::PunchLight
                | Action::PunchHeavy
                | Action::KickLight
                | Action::KickHeavy
                | Action::CrouchKick
                | Action::JumpAttack
                | Action::SpecialProj
                | Action::SpecialRush
        )
    }

    pub fn is_blocking(&self) -> bool {
        matches!(self.action, Action::BlockStand | Action::BlockCrouch)
    }

    pub fn pose_index(&self) -> usize {
        // 0: Idle, 1: Walk, 2: Crouch, 3: Punch, 4: Kick, 5: Jump, 6: CrouchKick
        match self.action {
            Action::Idle | Action::BlockStand | Action::Victory => 0,
            Action::Walk => if ((self.anim_tick / 7) & 1) == 0 { 1 } else { 0 },
            Action::Crouch | Action::BlockCrouch => 2,
            Action::PunchLight | Action::PunchHeavy | Action::SpecialProj => 3,
            Action::KickLight | Action::KickHeavy | Action::SpecialRush => 4,
            Action::Jump | Action::JumpAttack => 5,
            Action::CrouchKick => 6,
            Action::HitStun | Action::Knockdown => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub owner: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub damage: i32,
    pub color: (u8, u8, u8),
    pub timer: u16,
}

#[derive(Clone, Debug)]
struct HitSpark {
    x: f32,
    y: f32,
    timer: u8,
    big: bool,
    block: bool,
}

/// 4-phase authentic Street Fighter II': Hyper Fighting attract loop:
/// 0 = Skyscraper Intro, 1 = Clean Royal-Blue Title, 2 = World Map Roster Preview, 3 = Live Turbo Demo Fight.
const ATTRACT_PHASE_DURATIONS: [u16; 4] = [200, 230, 190, 440];
const DEMO_MATCHUPS: [(usize, usize, usize); 6] = [
    (0, 6, 0),  // Ryu vs Ken in Suzaku Castle
    (1, 7, 1),  // E. Honda vs Chun-Li in Bathhouse
    (2, 8, 2),  // Blanka vs Zangief in Brazil
    (3, 9, 3),  // Guile vs Dhalsim in Air Force Base
    (4, 10, 4), // Balrog vs Sagat in Las Vegas
    (11, 10, 5),// M. Bison vs Sagat in Elephant Temple
];

pub struct StreetFighter2Game {
    pub mode: GameMode,
    pub free_play: bool,
    pub credits: u8,
    pub two_player: bool,
    pub frame_count: u64,
    pub state_timer: u16,
    pub attract_phase: u8,
    pub attract_cycle: usize,

    pub p1_cursor: usize,
    pub p2_cursor: usize,
    pub p1_locked: bool,
    pub p2_locked: bool,
    pub select_cd: [u8; 2],

    pub stage_idx: usize,
    pub ladder_pos: usize,
    pub ladder_order: [usize; 12],
    pub round_num: u8,
    pub round_timer_frames: i32,
    pub hitstop: u8,
    pub shake_timer: u8,
    pub winner_idx: Option<usize>,
    pub was_perfect: bool,

    pub fighters: [FighterState; 2],
    pub projectiles: Vec<Projectile>,
    sparks: Vec<HitSpark>,

    pub score: u32,
    pub high_score: u32,
    pub win_streak: u32,
    pub framebuffer: Vec<u8>,
    pub audio_samples: Vec<f32>,
    pub sound: SoundEngine,
    pub assets: AssetCache,

    prev_inputs: GameInputs,
    rng_state: u64,
}

impl StreetFighter2Game {
    pub fn new(free_play: bool) -> Self {
        let mut game = Self {
            mode: GameMode::Attract,
            free_play,
            credits: 0,
            two_player: false,
            frame_count: 0,
            state_timer: 0,
            attract_phase: 0,
            attract_cycle: 0,
            p1_cursor: 0, // Ryu
            p2_cursor: 6, // Ken
            p1_locked: false,
            p2_locked: false,
            select_cd: [0, 0],
            stage_idx: 0,
            ladder_pos: 0,
            ladder_order: [1, 2, 3, 6, 7, 8, 9, 0, 4, 5, 10, 11],
            round_num: 1,
            round_timer_frames: ROUND_SECONDS * 60,
            hitstop: 0,
            shake_timer: 0,
            winner_idx: None,
            was_perfect: false,
            fighters: [
                FighterState::new(0, 116.0, true, false, false),
                FighterState::new(6, 268.0, false, false, true),
            ],
            projectiles: Vec::new(),
            sparks: Vec::new(),
            score: 0,
            high_score: 50_000,
            win_streak: 0,
            framebuffer: vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            audio_samples: Vec::with_capacity(735),
            sound: SoundEngine::new(),
            assets: AssetCache::new(),
            prev_inputs: GameInputs::default(),
            rng_state: 0x5346_3254_1992_0001,
        };
        game.render();
        game
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.state_timer = 0;
        self.attract_phase = 0;
        self.two_player = false;
        self.p1_locked = false;
        self.p2_locked = false;
        self.projectiles.clear();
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

    fn build_ladder(&mut self, p1_id: usize) {
        let mut world: Vec<usize> = (0..8).filter(|&i| i != p1_id).collect();
        for i in (1..world.len()).rev() {
            let j = (self.next_rand() as usize) % (i + 1);
            world.swap(i, j);
        }
        let mut idx = 0;
        for id in world {
            self.ladder_order[idx] = id;
            idx += 1;
        }
        if idx < 8 {
            self.ladder_order[idx] = p1_id;
        }
        // Iconic 4 Grand Masters at the top of the ladder!
        self.ladder_order[8] = 4;  // Balrog
        self.ladder_order[9] = 5;  // Vega
        self.ladder_order[10] = 10; // Sagat
        self.ladder_order[11] = 11; // M. Bison
        self.ladder_pos = 0;
    }

    pub fn start_char_select(&mut self, two_player: bool) {
        self.two_player = two_player;
        self.mode = GameMode::CharSelect;
        self.state_timer = 0;
        self.p1_locked = false;
        self.p2_locked = false;
        self.select_cd = [10, 10];
        self.sound.play_sfx(SFX_START);
        self.sound.play_music(SFX_MUS_SELECT, true);
    }

    pub fn begin_match(&mut self, p1_id: usize, p2_id: usize, stage_idx: usize) {
        self.stage_idx = stage_idx % NUM_STAGES;
        let mirror = p1_id == p2_id;
        self.fighters = [
            FighterState::new(p1_id, 116.0, true, false, false),
            FighterState::new(p2_id, 268.0, false, mirror, !self.two_player),
        ];
        self.round_num = 1;
        self.mode = GameMode::VsScreen;
        self.state_timer = 0;
        self.sound.play_music(SFX_MUS_SELECT, false);
    }

    pub fn begin_round(&mut self) {
        self.mode = GameMode::RoundIntro;
        self.state_timer = 0;
        self.round_timer_frames = ROUND_SECONDS * 60;
        self.projectiles.clear();
        self.sparks.clear();
        self.hitstop = 0;
        self.shake_timer = 0;
        self.winner_idx = None;
        self.was_perfect = false;

        for i in 0..2 {
            let f = &mut self.fighters[i];
            f.x = if i == 0 { 116.0 } else { 268.0 };
            f.y = FLOOR_Y;
            f.vx = 0.0;
            f.vy = 0.0;
            f.facing_right = i == 0;
            f.hp = MAX_HP;
            f.trail_hp = MAX_HP as f32;
            f.action = Action::Idle;
            f.action_timer = 0;
            f.hit_applied = false;
            f.hit_flash = 0;
            f.took_damage = false;
        }
        self.sound.play_sfx(SFX_ROUND);
        self.sound.play_music(SFX_MUS_STAGE, true);
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin_edge = (inputs.coin1 && !self.prev_inputs.coin1)
            || (inputs.coin2 && !self.prev_inputs.coin2);
        if coin_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.sound.play_sfx(SFX_COIN);
        }

        let start1_edge = inputs.start1 && !self.prev_inputs.start1;
        let start2_edge = inputs.start2 && !self.prev_inputs.start2;
        let p1_confirm = start1_edge || (inputs.p1.any_attack() && !self.prev_inputs.p1.any_attack());
        let p2_confirm = start2_edge || (inputs.p2.any_attack() && !self.prev_inputs.p2.any_attack());

        if self.shake_timer > 0 {
            self.shake_timer -= 1;
        }

        // Mid-game 2P Challenger Join-In!
        if self.mode == GameMode::Fighting && !self.two_player && start2_edge && self.can_spend_credit(1) {
            self.spend_credit(1);
            self.start_char_select(true);
            self.prev_inputs = inputs;
            self.render();
            self.sound.render_frame(&mut self.audio_samples);
            return;
        }

        match self.mode {
            GameMode::Attract => {
                self.step_attract(start1_edge, start2_edge, p1_confirm);
            }
            GameMode::CharSelect => {
                self.step_char_select(inputs, start2_edge, p1_confirm, p2_confirm);
            }
            GameMode::VsScreen => {
                self.state_timer = self.state_timer.saturating_add(1);
                if self.state_timer >= 95 || (self.state_timer >= 20 && (p1_confirm || p2_confirm)) {
                    self.begin_round();
                }
            }
            GameMode::RoundIntro => {
                self.state_timer = self.state_timer.saturating_add(1);
                self.fighters[0].anim_tick = self.fighters[0].anim_tick.wrapping_add(1);
                self.fighters[1].anim_tick = self.fighters[1].anim_tick.wrapping_add(1);
                if self.state_timer == 54 {
                    self.sound.play_sfx(SFX_FIGHT);
                }
                if self.state_timer >= 86 {
                    self.mode = GameMode::Fighting;
                    self.state_timer = 0;
                }
            }
            GameMode::Fighting => {
                self.step_combat(inputs, false);
            }
            GameMode::RoundOver => {
                self.step_round_over(start1_edge);
            }
            GameMode::Continue => {
                self.state_timer = self.state_timer.saturating_add(1);
                if p1_confirm && self.can_spend_credit(1) {
                    self.spend_credit(1);
                    let p1 = self.fighters[0].fighter_id;
                    let p2 = self.fighters[1].fighter_id;
                    let st = self.stage_idx;
                    self.begin_match(p1, p2, st);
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

        if self.score > self.high_score {
            self.high_score = self.score;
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
                self.sound.play_music(SFX_MUS_TITLE, true);
            } else if phase == 3 {
                let (f0, f1, st) = DEMO_MATCHUPS[self.attract_cycle % DEMO_MATCHUPS.len()];
                self.stage_idx = st % NUM_STAGES;
                self.fighters = [
                    FighterState::new(f0, 116.0, true, false, true),
                    FighterState::new(f1, 268.0, false, f0 == f1, true),
                ];
                self.round_timer_frames = ROUND_SECONDS * 60;
                self.projectiles.clear();
                self.sparks.clear();
                self.sound.play_music(SFX_MUS_STAGE, true);
            }
        }
        if phase == 0 && self.state_timer == 68 {
            self.sound.play_sfx(SFX_HIT_HEAVY);
            self.shake_timer = 10;
        }
        if phase == 3 {
            if self.state_timer == 14 {
                self.sound.play_sfx(SFX_FIGHT);
            } else if self.state_timer > 24 {
                self.step_combat(GameInputs::default(), true);
                self.mode = GameMode::Attract;
            }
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

    fn step_char_select(
        &mut self,
        inputs: GameInputs,
        start2_edge: bool,
        p1_confirm: bool,
        p2_confirm: bool,
    ) {
        self.state_timer = self.state_timer.saturating_add(1);
        if !self.two_player && start2_edge && self.can_spend_credit(1) {
            self.spend_credit(1);
            self.two_player = true;
            self.sound.play_sfx(SFX_START);
        }

        let pads = [inputs.p1, inputs.p2];
        for p in 0..2 {
            if p == 1 && !self.two_player {
                continue;
            }
            if self.select_cd[p] > 0 {
                self.select_cd[p] -= 1;
            }
            let locked = if p == 0 { self.p1_locked } else { self.p2_locked };
            if locked || self.select_cd[p] > 0 {
                continue;
            }
            let cur = if p == 0 { &mut self.p1_cursor } else { &mut self.p2_cursor };
            let mut col = (*cur % 6) as i32;
            let mut row = (*cur / 6) as i32;
            let mut moved = false;
            if pads[p].left { col = (col + 5) % 6; moved = true; }
            else if pads[p].right { col = (col + 1) % 6; moved = true; }
            else if pads[p].up || pads[p].down { row = 1 - row; moved = true; }
            if moved {
                *cur = (row as usize) * 6 + (col as usize);
                self.select_cd[p] = 9;
                self.sound.play_sfx(SFX_CURSOR);
            }
        }

        if !self.p1_locked && p1_confirm && self.state_timer > 10 {
            self.p1_locked = true;
            self.sound.play_sfx(SFX_START);
            if !self.two_player {
                self.build_ladder(self.p1_cursor);
                self.state_timer = 1000;
            }
        }
        if self.two_player && !self.p2_locked && p2_confirm && self.state_timer > 10 {
            self.p2_locked = true;
            self.sound.play_sfx(SFX_START);
        }

        let ready = self.p1_locked && (!self.two_player || self.p2_locked);
        if ready {
            if self.state_timer < 1000 {
                self.state_timer = 1000;
            } else if self.state_timer >= 1035 {
                let p1 = self.p1_cursor;
                let p2 = if self.two_player {
                    self.p2_cursor
                } else {
                    self.ladder_order[self.ladder_pos]
                };
                let st = FIGHTERS[p2].stage_idx;
                self.begin_match(p1, p2, st);
            }
        }
    }

    fn step_combat(&mut self, inputs: GameInputs, is_demo: bool) {
        if self.hitstop > 0 {
            self.hitstop -= 1;
            return;
        }

        if !is_demo {
            if self.round_timer_frames > 0 {
                self.round_timer_frames -= 1;
            } else {
                let w = if self.fighters[0].hp >= self.fighters[1].hp { 0 } else { 1 };
                self.finish_round(w);
                return;
            }
        }

        let pad0 = if self.fighters[0].ai_controlled { self.compute_ai_pad(0) } else { inputs.p1 };
        let pad1 = if self.fighters[1].ai_controlled { self.compute_ai_pad(1) } else { inputs.p2 };
        let pads = [pad0, pad1];

        for i in 0..2 {
            let opp_x = self.fighters[1 - i].x;
            let f = &mut self.fighters[i];
            if !f.airborne() && !f.is_attacking() && !matches!(f.action, Action::HitStun | Action::Knockdown) {
                f.facing_right = opp_x >= f.x;
            }
        }

        for i in 0..2 {
            self.step_fighter(i, pads[i]);
        }

        // Pushbox separation
        let dx = self.fighters[1].x - self.fighters[0].x;
        let min_sep = 42.0;
        if dx.abs() < min_sep && (self.fighters[0].y - self.fighters[1].y).abs() < 54.0 {
            let push = (min_sep - dx.abs()) * 0.5;
            if dx >= 0.0 {
                self.fighters[0].x -= push;
                self.fighters[1].x += push;
            } else {
                self.fighters[0].x += push;
                self.fighters[1].x -= push;
            }
        }
        for i in 0..2 {
            self.fighters[i].x = self.fighters[i].x.clamp(28.0, SCREEN_WIDTH as f32 - 28.0);
        }

        // Resolve melee hits
        self.resolve_melee(0, 1, is_demo);
        if self.mode == GameMode::Fighting || is_demo {
            self.resolve_melee(1, 0, is_demo);
        }

        // Projectiles & sparks
        self.step_projectiles(is_demo);
        self.sparks.retain_mut(|s| {
            if s.timer <= 1 { false } else { s.timer -= 1; true }
        });

        for i in 0..2 {
            let f = &mut self.fighters[i];
            if is_demo {
                f.hp = f.hp.max(24);
            }
            let t = f.hp as f32;
            if f.trail_hp > t {
                f.trail_hp = (f.trail_hp - 1.1).max(t);
            } else {
                f.trail_hp = t;
            }
        }
    }

    fn step_fighter(&mut self, idx: usize, pad: FighterPad) {
        let info = FIGHTERS[self.fighters[idx].fighter_id];
        let prev = self.fighters[idx].prev_pad;
        let lp_e = pad.lp && !prev.lp;
        let mp_e = pad.mp && !prev.mp;
        let hp_e = pad.hp && !prev.hp;
        let lk_e = pad.lk && !prev.lk;
        let mk_e = pad.mk && !prev.mk;
        let hk_e = pad.hk && !prev.hk;
        self.fighters[idx].prev_pad = pad;

        self.fighters[idx].anim_tick = self.fighters[idx].anim_tick.wrapping_add(1);
        if self.fighters[idx].hit_flash > 0 {
            self.fighters[idx].hit_flash -= 1;
        }

        // Physics
        self.fighters[idx].x += self.fighters[idx].vx;
        if self.fighters[idx].airborne() || self.fighters[idx].vy < 0.0 {
            self.fighters[idx].y += self.fighters[idx].vy;
            self.fighters[idx].vy += 0.56;
            if self.fighters[idx].y >= FLOOR_Y {
                self.fighters[idx].y = FLOOR_Y;
                self.fighters[idx].vy = 0.0;
                self.fighters[idx].vx = 0.0;
                if matches!(self.fighters[idx].action, Action::Jump | Action::JumpAttack) {
                    self.fighters[idx].action = Action::Idle;
                    self.fighters[idx].action_timer = 0;
                } else if self.fighters[idx].action == Action::Knockdown {
                    self.sound.play_sfx(SFX_GROUND_THUD);
                    self.shake_timer = 7;
                }
            }
        } else {
            self.fighters[idx].vx *= 0.78;
        }

        if self.fighters[idx].action_timer > 0 {
            self.fighters[idx].action_timer -= 1;
            let act = self.fighters[idx].action;

            if act == Action::SpecialProj && self.fighters[idx].action_timer == 12 && !self.fighters[idx].hit_applied {
                self.fighters[idx].hit_applied = true;
                let dir = if self.fighters[idx].facing_right { 1.0 } else { -1.0 };
                self.projectiles.push(Projectile {
                    owner: idx,
                    x: self.fighters[idx].x + dir * 28.0,
                    y: self.fighters[idx].y - 54.0,
                    vx: dir * 5.2,
                    damage: 20,
                    color: info.proj_color,
                    timer: 0,
                });
            }
            if act == Action::SpecialRush && self.fighters[idx].action_timer > 6 {
                let dir = if self.fighters[idx].facing_right { 1.0 } else { -1.0 };
                self.fighters[idx].vx = dir * 4.8;
            }
            if act == Action::Jump && self.fighters[idx].airborne() && (lp_e || mp_e || hp_e || lk_e || mk_e || hk_e) {
                self.fighters[idx].action = Action::JumpAttack;
                self.fighters[idx].hit_applied = false;
                self.sound.play_sfx(SFX_SWING_HEAVY);
            }

            if self.fighters[idx].action_timer == 0 && !self.fighters[idx].airborne() {
                self.fighters[idx].action = Action::Idle;
            }
            return;
        }

        if self.fighters[idx].airborne() {
            if lp_e || mp_e || hp_e || lk_e || mk_e || hk_e {
                self.fighters[idx].action = Action::JumpAttack;
                self.fighters[idx].action_timer = 14;
                self.fighters[idx].hit_applied = false;
                self.sound.play_sfx(SFX_SWING_HEAVY);
            }
            return;
        }

        let facing = self.fighters[idx].facing_right;
        let fwd = (facing && pad.right) || (!facing && pad.left);
        let back = (facing && pad.left) || (!facing && pad.right);

        // Special moves: Projectile (LP+MP or Down+Fwd+Punch), Rush/Dragon Punch (LK+MK or Down+Back+Kick)
        let proj_trig = (pad.lp && mp_e) || (pad.mp && lp_e) || (pad.down && fwd && (lp_e || mp_e || hp_e));
        let rush_trig = (pad.lk && mk_e) || (pad.mk && lk_e) || (pad.down && back && (lk_e || mk_e || hk_e));
        if proj_trig && !self.projectiles.iter().any(|p| p.owner == idx) {
            self.fighters[idx].action = Action::SpecialProj;
            self.fighters[idx].action_timer = 20;
            self.fighters[idx].hit_applied = false;
            self.fighters[idx].vx = 0.0;
            self.sound.play_sfx(info.proj_sfx);
            return;
        }
        if rush_trig {
            self.fighters[idx].action = Action::SpecialRush;
            self.fighters[idx].action_timer = 22;
            self.fighters[idx].hit_applied = false;
            self.fighters[idx].vy = -6.2;
            self.fighters[idx].y -= 1.0;
            self.sound.play_sfx(info.rush_sfx);
            return;
        }

        // 6-button Normal Attacks
        if pad.down && (lk_e || mk_e || hk_e) {
            self.fighters[idx].action = Action::CrouchKick;
            self.fighters[idx].action_timer = 16;
            self.fighters[idx].hit_applied = false;
            self.sound.play_sfx(SFX_SWING_HEAVY);
            return;
        }
        if hp_e || mp_e {
            self.fighters[idx].action = Action::PunchHeavy;
            self.fighters[idx].action_timer = 17;
            self.fighters[idx].hit_applied = false;
            self.sound.play_sfx(SFX_SWING_HEAVY);
            return;
        }
        if lp_e {
            self.fighters[idx].action = Action::PunchLight;
            self.fighters[idx].action_timer = 11;
            self.fighters[idx].hit_applied = false;
            self.sound.play_sfx(SFX_SWING_LIGHT);
            return;
        }
        if hk_e || mk_e {
            self.fighters[idx].action = Action::KickHeavy;
            self.fighters[idx].action_timer = 19;
            self.fighters[idx].hit_applied = false;
            self.sound.play_sfx(SFX_SWING_HEAVY);
            return;
        }
        if lk_e {
            self.fighters[idx].action = Action::KickLight;
            self.fighters[idx].action_timer = 13;
            self.fighters[idx].hit_applied = false;
            self.sound.play_sfx(SFX_SWING_LIGHT);
            return;
        }

        // Jump
        if pad.up {
            let dir_x = f32::from(i8::from(pad.right) - i8::from(pad.left));
            self.fighters[idx].vy = info.jump_vy;
            self.fighters[idx].vx = dir_x * info.speed * 1.15;
            self.fighters[idx].y -= 1.0;
            self.fighters[idx].action = Action::Jump;
            self.fighters[idx].action_timer = 26;
            return;
        }

        // Back-to-Block when opponent is attacking or projectile is incoming!
        let opp_atk = self.fighters[1 - idx].is_attacking()
            || self.projectiles.iter().any(|p| p.owner != idx);
        if back && opp_atk {
            self.fighters[idx].vx = 0.0;
            self.fighters[idx].action = if pad.down { Action::BlockCrouch } else { Action::BlockStand };
            return;
        }

        if pad.down {
            self.fighters[idx].vx = 0.0;
            self.fighters[idx].action = Action::Crouch;
        } else if fwd {
            self.fighters[idx].vx = if facing { info.speed } else { -info.speed };
            self.fighters[idx].action = Action::Walk;
        } else if back {
            self.fighters[idx].vx = if facing { -info.speed * 0.85 } else { info.speed * 0.85 };
            self.fighters[idx].action = Action::Walk;
        } else {
            self.fighters[idx].vx = 0.0;
            self.fighters[idx].action = Action::Idle;
        }
    }

    fn resolve_melee(&mut self, atk: usize, def: usize, is_demo: bool) {
        let act = self.fighters[atk].action;
        if !self.fighters[atk].is_attacking() || act == Action::SpecialProj || self.fighters[atk].hit_applied {
            return;
        }
        if self.fighters[atk].action_timer > 12 {
            return;
        }

        let (dmg, range, heavy, low) = match act {
            Action::PunchLight => (12, 54.0, false, false),
            Action::PunchHeavy => (22, 62.0, true, false),
            Action::KickLight => (14, 58.0, false, false),
            Action::KickHeavy => (24, 68.0, true, false),
            Action::CrouchKick => (18, 66.0, true, true),
            Action::JumpAttack => (20, 62.0, true, false),
            Action::SpecialRush => (28, 68.0, true, false),
            _ => return,
        };

        let dx = self.fighters[def].x - self.fighters[atk].x;
        let dy = (self.fighters[def].y - self.fighters[atk].y).abs();
        let facing = self.fighters[atk].facing_right;
        let in_front = (facing && dx >= -10.0 && dx <= range) || (!facing && dx <= 10.0 && -dx <= range);
        if !in_front || dy > 56.0 {
            return;
        }

        self.fighters[atk].hit_applied = true;
        self.apply_hit(atk, def, dmg, heavy, low, facing, is_demo);
    }

    fn apply_hit(&mut self, atk: usize, def: usize, dmg: i32, heavy: bool, low: bool, from_left: bool, is_demo: bool) {
        let dir = if from_left { 1.0 } else { -1.0 };
        let blocked = self.fighters[def].is_blocking()
            && !(low && self.fighters[def].action == Action::BlockStand);
        if blocked {
            self.fighters[def].hp = (self.fighters[def].hp - 2).max(1);
            self.fighters[def].vx = dir * 2.8;
            self.sound.play_sfx(SFX_BLOCK);
            self.sparks.push(HitSpark { x: self.fighters[def].x - dir * 12.0, y: self.fighters[def].y - 54.0, timer: 8, big: false, block: true });
            return;
        }

        self.fighters[def].hp = (self.fighters[def].hp - dmg).max(0);
        self.fighters[def].took_damage = true;
        self.fighters[def].hit_flash = 3;
        self.hitstop = if heavy { 5 } else { 3 };
        if atk == 0 && !is_demo {
            self.score += (dmg as u32) * 100;
        }
        self.sparks.push(HitSpark {
            x: self.fighters[def].x,
            y: self.fighters[def].y - if low { 24.0 } else { 58.0 },
            timer: 10,
            big: heavy,
            block: false,
        });
        self.sound.play_sfx(if heavy { SFX_HIT_HEAVY } else { SFX_HIT_LIGHT });
        if heavy {
            self.shake_timer = 7;
        }

        if self.fighters[def].hp <= 0 && !is_demo {
            self.fighters[def].action = Action::Knockdown;
            self.fighters[def].action_timer = 45;
            self.fighters[def].vx = dir * 4.5;
            self.fighters[def].vy = -7.2;
            self.fighters[def].y -= 1.0;
            self.sound.play_sfx(SFX_KO_SCREAM);
            self.finish_round(atk);
            return;
        }

        if heavy && low {
            self.fighters[def].action = Action::Knockdown;
            self.fighters[def].action_timer = 26;
            self.fighters[def].vx = dir * 3.8;
            self.fighters[def].vy = -4.5;
            self.fighters[def].y -= 1.0;
        } else {
            self.fighters[def].action = Action::HitStun;
            self.fighters[def].action_timer = if heavy { 15 } else { 10 };
            self.fighters[def].vx = dir * if heavy { 4.2 } else { 2.4 };
        }
    }

    fn finish_round(&mut self, winner: usize) {
        self.mode = GameMode::RoundOver;
        self.state_timer = 0;
        self.winner_idx = Some(winner);
        self.was_perfect = !self.fighters[winner].took_damage && self.fighters[winner].hp == MAX_HP;
        self.fighters[winner].rounds_won = self.fighters[winner].rounds_won.saturating_add(1);
        self.fighters[winner].action = Action::Victory;
        self.fighters[winner].vx = 0.0;
    }

    fn step_round_over(&mut self, start1_edge: bool) {
        self.state_timer = self.state_timer.saturating_add(1);
        for i in 0..2 {
            if self.fighters[i].hit_flash > 0 {
                self.fighters[i].hit_flash -= 1;
            }
            let t = self.fighters[i].hp as f32;
            if self.fighters[i].trail_hp > t {
                self.fighters[i].trail_hp = (self.fighters[i].trail_hp - 1.8).max(t);
            }
            self.fighters[i].x = (self.fighters[i].x + self.fighters[i].vx).clamp(28.0, SCREEN_WIDTH as f32 - 28.0);
            if self.fighters[i].airborne() || self.fighters[i].vy < 0.0 {
                self.fighters[i].y += self.fighters[i].vy;
                self.fighters[i].vy += 0.54;
                if self.fighters[i].y >= FLOOR_Y {
                    self.fighters[i].y = FLOOR_Y;
                    self.fighters[i].vy = 0.0;
                    self.fighters[i].vx *= 0.35;
                    self.sound.play_sfx(SFX_GROUND_THUD);
                }
            } else {
                self.fighters[i].vx *= 0.78;
            }
        }
        if self.state_timer == 26 {
            self.sound.play_sfx(SFX_YOU_WIN);
        }
        if self.state_timer == 72 && self.was_perfect {
            self.sound.play_sfx(SFX_PERFECT);
        }
        if self.state_timer >= 165 || (self.state_timer >= 85 && start1_edge) {
            let w = self.winner_idx.unwrap_or(0);
            if self.fighters[w].rounds_won >= 2 {
                if self.two_player {
                    self.start_char_select(true);
                } else if w == 0 {
                    self.win_streak += 1;
                    self.score += 10_000 + if self.was_perfect { 10_000 } else { 0 };
                    if self.ladder_pos + 1 >= self.ladder_order.len() {
                        self.mode = GameMode::VictoryEnding;
                        self.state_timer = 0;
                        self.sound.play_sfx(SFX_CHEER);
                    } else {
                        self.ladder_pos += 1;
                        let p1 = self.fighters[0].fighter_id;
                        let p2 = self.ladder_order[self.ladder_pos];
                        self.begin_match(p1, p2, FIGHTERS[p2].stage_idx);
                    }
                } else {
                    self.mode = GameMode::Continue;
                    self.state_timer = 0;
                    self.sound.play_sfx(SFX_LAUGH);
                }
            } else {
                self.round_num += 1;
                self.begin_round();
            }
        }
    }

    fn step_projectiles(&mut self, is_demo: bool) {
        let mut i = 0;
        while i < self.projectiles.len() {
            self.projectiles[i].x += self.projectiles[i].vx;
            self.projectiles[i].timer += 1;
            let p = self.projectiles[i].clone();
            if p.x < -20.0 || p.x > SCREEN_WIDTH as f32 + 20.0 || p.timer > 110 {
                self.projectiles.remove(i);
                continue;
            }
            let def = 1 - p.owner;
            if (self.fighters[def].x - p.x).abs() < 26.0 && (self.fighters[def].y - 52.0 - p.y).abs() < 46.0 {
                self.projectiles.remove(i);
                self.apply_hit(p.owner, def, p.damage, true, false, p.vx > 0.0, is_demo);
                continue;
            }
            i += 1;
        }
    }

    fn compute_ai_pad(&mut self, idx: usize) -> FighterPad {
        let opp = 1 - idx;
        let mut pad = FighterPad::default();
        let dx = self.fighters[opp].x - self.fighters[idx].x;
        let abs_d = dx.abs();
        let toward_right = dx > 0.0;

        if self.fighters[idx].ai_cd > 0 {
            self.fighters[idx].ai_cd -= 1;
        }

        // Reactive block
        if (self.fighters[opp].is_attacking() && abs_d < 80.0)
            || self.projectiles.iter().any(|p| p.owner == opp && (p.x - self.fighters[idx].x).abs() < 75.0)
        {
            if (self.next_rand() % 100) < 42 {
                if toward_right { pad.left = true; } else { pad.right = true; }
                return pad;
            }
        }

        if self.fighters[idx].ai_cd == 0 {
            let r = self.next_rand() % 100;
            if abs_d < 64.0 {
                if r < 26 { pad.hp = true; }
                else if r < 52 { pad.hk = true; }
                else if r < 74 { pad.down = true; pad.hk = true; }
                else { pad.lp = true; }
                self.fighters[idx].ai_cd = 18;
                return pad;
            } else if abs_d > 110.0 && r < 22 {
                pad.lp = true;
                pad.mp = true; // Hadouken / Sonic Boom / Tiger Shot!
                self.fighters[idx].ai_cd = 34;
                return pad;
            }
        }

        if abs_d > 62.0 {
            if toward_right { pad.right = true; } else { pad.left = true; }
            if abs_d > 120.0 && (self.next_rand() % 95) == 0 {
                pad.up = true;
            }
        }
        pad
    }

    // =========================================================================
    // RENDERING (384 x 224 RGBA)
    // =========================================================================

    pub fn render(&mut self) {
        match self.mode {
            GameMode::Attract => self.render_attract(),
            GameMode::CharSelect => self.render_char_select(),
            GameMode::VsScreen => self.render_vs_screen(),
            GameMode::Continue => {
                self.render_arena_scene(false);
                self.fill_rect_alpha(86, 62, 212, 96, 8, 12, 34, 225);
                draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 74, "CONTINUE?", 2, (255, 230, 60), (240, 110, 25));
                let cd = ((600 - self.state_timer.min(600)) / 60).min(9);
                draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 102, &format!("{}", cd), 2, (255, 255, 255), (180, 200, 255));
                draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 134, if self.free_play { "FREE PLAY - PRESS START" } else { "INSERT COIN & START" }, 1, (140, 255, 160), (50, 195, 75));
            }
            GameMode::VictoryEnding => {
                self.blit_full_screen(BG_TITLE_CLEAN);
                draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 166, "WORLD WARRIOR CHAMPION!", 1, (255, 240, 80), (245, 130, 30));
                draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 188, &format!("SCORE {:07}", self.score), 1, (150, 255, 170), (50, 205, 80));
                draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 204, "STREET FIGHTER II'", 1, (255, 230, 65), (235, 90, 25));
            }
            _ => self.render_arena_scene(false),
        }
    }

    fn blit_full_screen(&mut self, bg_id: usize) {
        let sc = &self.assets.screens[bg_id];
        let len = self.framebuffer.len().min(sc.rgba.len());
        self.framebuffer[..len].copy_from_slice(&sc.rgba[..len]);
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
                    self.framebuffer[di] = ((r as u16 * alpha + self.framebuffer[di] as u16 * inv) / 255) as u8;
                    self.framebuffer[di + 1] = ((g as u16 * alpha + self.framebuffer[di + 1] as u16 * inv) / 255) as u8;
                    self.framebuffer[di + 2] = ((b as u16 * alpha + self.framebuffer[di + 2] as u16 * inv) / 255) as u8;
                    self.framebuffer[di + 3] = 255;
                }
            }
        }
    }

    fn draw_rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, r: u8, g: u8, b: u8) {
        self.fill_rect_alpha(x, y, w, t, r, g, b, 255);
        self.fill_rect_alpha(x, y + h - t, w, t, r, g, b, 255);
        self.fill_rect_alpha(x, y, t, h, r, g, b, 255);
        self.fill_rect_alpha(x + w - t, y, t, h, r, g, b, 255);
    }

    fn render_attract(&mut self) {
        match self.attract_phase {
            0 => {
                // Phase 0: Iconic Skyscraper Street Brawl Intro!
                let bg = if self.state_timer < 66 {
                    BG_INTRO_BRAWL
                } else if self.state_timer < 128 {
                    BG_INTRO_PUNCH
                } else {
                    BG_INTRO_SIGN
                };
                self.blit_full_screen(bg);
                if self.state_timer >= 66 && self.state_timer <= 71 {
                    self.fill_rect_alpha(0, 0, SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32, 255, 255, 255, 90);
                }
                if ((self.frame_count / 20) & 1) == 0 {
                    draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 198, if self.free_play { "FREE PLAY - PRESS START" } else { "INSERT COIN" }, 1, (255, 240, 90), (235, 120, 25));
                }
            }
            1 => {
                // Phase 1: Clean Royal-Blue STREET FIGHTER II' HYPER FIGHTING Title Screen!
                self.blit_full_screen(BG_TITLE_CLEAN);
                if ((self.frame_count / 20) & 1) == 0 {
                    let prompt = if self.free_play {
                        "FREE PLAY  -  PUSH START"
                    } else if self.credits > 0 {
                        "PUSH 1P OR 2P START"
                    } else {
                        "INSERT COIN"
                    };
                    draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 178, prompt, 1, (255, 245, 110), (245, 130, 25));
                }
                // Clean game title replacing year, company name, and copyright notice
                draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 198, "STREET FIGHTER II'", 2, (255, 235, 65), (235, 75, 25));
            }
            2 => {
                // Phase 2: Animated 12-Fighter World Map Preview
                self.blit_full_screen(BG_CHAR_SELECT);
                let p1 = ((self.state_timer / 24) as usize) % 6;
                let p2 = 6 + (((self.state_timer / 24) as usize) % 6);
                let spr1 = &self.assets.sprites[PORTRAIT_BASE + p1];
                blit_sprite_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, spr1, 48, 224, false, false, (0, 0, 0));
                let spr2 = &self.assets.sprites[PORTRAIT_BASE + p2];
                blit_sprite_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, spr2, 336, 224, true, false, (0, 0, 0));
                draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 16, 116, FIGHTERS[p1].name, 1, (255, 240, 90), (235, 110, 25));
                draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 304, 116, FIGHTERS[p2].name, 1, (255, 240, 90), (235, 110, 25));
                if ((self.frame_count / 20) & 1) == 0 {
                    draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 128, if self.free_play { "FREE PLAY" } else { "INSERT COIN" }, 1, (255, 245, 120), (235, 130, 30));
                }
            }
            _ => {
                // Phase 3: Live AI vs AI Turbo Demo Fight!
                self.render_arena_scene(true);
                if self.state_timer < 28 {
                    draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 92, "FIGHT!", 2, (255, 230, 60), (235, 50, 25));
                }
                if ((self.frame_count / 20) & 1) == 0 {
                    draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 206, if self.free_play { "FREE PLAY - PRESS START" } else { "INSERT COIN" }, 1, (255, 240, 90), (235, 100, 25));
                }
            }
        }
    }

    fn render_char_select(&mut self) {
        self.blit_full_screen(BG_CHAR_SELECT);

        // Authentic large CPS-1 side portraits!
        let spr1 = &self.assets.sprites[PORTRAIT_BASE + self.p1_cursor];
        blit_sprite_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, spr1, 48, 224, false, false, (0, 0, 0));
        draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 12, 106, "1P", 1, (90, 205, 255), (35, 110, 245));
        draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 12, 118, FIGHTERS[self.p1_cursor].name, 1, (255, 240, 90), (235, 115, 25));

        if self.two_player {
            let spr2 = &self.assets.sprites[PORTRAIT_BASE + self.p2_cursor];
            blit_sprite_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, spr2, 336, 224, true, false, (0, 0, 0));
            draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 316, 106, "2P", 1, (255, 100, 90), (220, 30, 30));
            draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 304, 118, FIGHTERS[self.p2_cursor].name, 1, (255, 240, 90), (235, 115, 25));
        } else {
            draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 298, 122, "2P PRESS", 1, (235, 240, 255), (150, 175, 230));
            draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 310, 134, "START", 1, (255, 235, 80), (235, 120, 25));
        }

        // Draw pulsing 1P (blue) & 2P (red) cursor boxes over the 6x2 portrait grid (x=104..280, y=144..216)
        let cell_w = 29;
        let cell_h = 34;
        let gx = 104;
        let gy = 146;
        let c1 = (self.p1_cursor % 6) as i32;
        let r1 = (self.p1_cursor / 6) as i32;
        if self.p1_locked || ((self.frame_count / 6) & 1) == 0 {
            self.draw_rect_outline(gx + c1 * cell_w, gy + r1 * cell_h, cell_w, cell_h, 2, 70, 195, 255);
        }
        if self.two_player && (self.p2_locked || ((self.frame_count / 6) & 1) == 0) {
            let c2 = (self.p2_cursor % 6) as i32;
            let r2 = (self.p2_cursor / 6) as i32;
            self.draw_rect_outline(gx + c2 * cell_w + 2, gy + r2 * cell_h + 2, cell_w - 4, cell_h - 4, 2, 255, 70, 70);
        }
    }

    fn render_vs_screen(&mut self) {
        self.fill_rect_alpha(0, 0, SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32, 10, 18, 68, 255);
        let f0 = self.fighters[0].fighter_id;
        let f1 = self.fighters[1].fighter_id;
        let s0 = &self.assets.sprites[PORTRAIT_BASE + f0];
        let s1 = &self.assets.sprites[PORTRAIT_BASE + f1];
        blit_sprite_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, s0, 86, 168, false, false, (0, 0, 0));
        blit_sprite_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, s1, 298, 168, true, false, (0, 0, 0));

        draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 24, STAGE_NAMES[self.stage_idx % NUM_STAGES], 1, (240, 245, 255), (160, 190, 245));
        draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 104, "VS", 3, (255, 235, 60), (235, 65, 25));
        draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 86, 182, FIGHTERS[f0].name, 2, (255, 240, 90), (235, 110, 25));
        draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 298, 182, FIGHTERS[f1].name, 2, (255, 240, 90), (235, 110, 25));
    }

    fn render_arena_scene(&mut self, is_demo: bool) {
        self.blit_full_screen(STAGE_BG_BASE + (self.stage_idx % NUM_STAGES));

        let shake_x = if self.shake_timer > 0 { ((self.frame_count as i32 * 5) % 5) - 2 } else { 0 };

        // Ground shadows
        for i in 0..2 {
            let sx = self.fighters[i].x as i32 + shake_x;
            self.fill_rect_alpha(sx - 24, FLOOR_Y as i32 - 3, 48, 6, 0, 0, 0, 115);
        }

        // Draw fighters (attacker on top!)
        let order = if self.fighters[0].is_attacking() && !self.fighters[1].is_attacking() {
            [1, 0]
        } else {
            [0, 1]
        };
        for &idx in &order {
            let f = &self.fighters[idx];
            let spr_id = FIGHTER_SPR_BASE + f.fighter_id * FIGHTER_POSE_STRIDE + f.pose_index();
            let spr = &self.assets.sprites[spr_id];
            let tint = if f.use_p2_tint { FIGHTERS[f.fighter_id].p2_tint } else { (0, 0, 0) };
            blit_sprite_rgba(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                spr,
                f.x as i32 + shake_x,
                f.y as i32,
                !f.facing_right,
                f.hit_flash > 0,
                tint,
            );
        }

        // Glowing Hadouken / Sonic Boom / Tiger Shot projectiles
        for i in 0..self.projectiles.len() {
            let (px, py, color) = (
                self.projectiles[i].x as i32,
                self.projectiles[i].y as i32,
                self.projectiles[i].color,
            );
            self.fill_rect_alpha(px - 14, py - 10, 28, 20, color.0, color.1, color.2, 130);
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, px - 9, py - 7, 18, 14, color);
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, px - 5, py - 4, 10, 8, (255, 255, 255));
        }

        // Hit / Block sparks
        for s in &self.sparks {
            let r = if s.big { 12 } else { 8 };
            let c1 = if s.block { (110, 210, 255) } else { (255, 235, 65) };
            let c2 = if s.block { (45, 120, 245) } else { (255, 85, 35) };
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, s.x as i32 - r, s.y as i32 - 2, r * 2, 4, c1);
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, s.x as i32 - 2, s.y as i32 - r, 4, r * 2, c2);
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, s.x as i32 - 3, s.y as i32 - 3, 6, 6, (255, 255, 255));
        }

        // Authentic SF2': Hyper Fighting Top HUD (Yellow/Red Health Bars + KO + 99 Timer!)
        self.render_hud(is_demo);

        // Center Round / Fight / Winner banners
        match self.mode {
            GameMode::RoundIntro => {
                if self.state_timer < 52 {
                    draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 86, &format!("ROUND {}", self.round_num), 2, (255, 235, 60), (235, 110, 25));
                } else {
                    draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 86, "FIGHT!", 2, (255, 235, 60), (235, 50, 25));
                }
            }
            GameMode::RoundOver => {
                if self.state_timer >= 20 {
                    if let Some(w) = self.winner_idx {
                        let msg = format!("{} WINS!", FIGHTERS[self.fighters[w].fighter_id].name);
                        draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 84, &msg, 2, (255, 240, 75), (235, 115, 25));
                        if self.was_perfect && self.state_timer >= 68 {
                            draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 112, "PERFECT!", 2, (140, 255, 175), (45, 200, 85));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn render_hud(&mut self, is_demo: bool) {
        // Top score bar
        draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 12, 4, &format!("1P {:06}", self.score), 1, (255, 245, 130), (235, 160, 40));
        draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, 4, &format!("HI {:06}", self.high_score), 1, (255, 245, 130), (235, 160, 40));
        let right_top = if is_demo || self.free_play { "FREE PLAY".to_string() } else { format!("CR {:02}", self.credits) };
        draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 316, 4, &right_top, 1, (255, 245, 130), (235, 160, 40));

        // Health bars (P1 left drains right-to-left toward KO, P2 right drains left-to-right toward KO)
        let by = 16;
        let bw = 152;
        let bh = 10;

        // P1 bar (x=18..170)
        put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 17, by - 1, bw + 2, bh + 2, (245, 245, 255));
        put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 18, by, bw, bh, (210, 24, 24));
        let p1_fill = ((self.fighters[0].hp.max(0) as f32 / MAX_HP as f32) * bw as f32) as i32;
        if p1_fill > 0 {
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 18 + (bw - p1_fill), by, p1_fill, bh, (250, 228, 30));
        }

        // P2 bar (x=214..366)
        put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 213, by - 1, bw + 2, bh + 2, (245, 245, 255));
        put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 214, by, bw, bh, (210, 24, 24));
        let p2_fill = ((self.fighters[1].hp.max(0) as f32 / MAX_HP as f32) * bw as f32) as i32;
        if p2_fill > 0 {
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 214, by, p2_fill, bh, (250, 228, 30));
        }

        // Center KO badge & 99-second timer
        put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 178, by - 2, 28, 14, (245, 245, 255));
        draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, by + 1, "KO", 1, (220, 35, 35), (165, 15, 15));
        let secs = ((self.round_timer_frames + 59) / 60).clamp(0, 99);
        draw_text_centered(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 192, by + 14, &format!("{:02}", secs), 2, (255, 235, 65), (235, 80, 25));

        // Fighter names & V-win stars
        draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 18, by + 13, FIGHTERS[self.fighters[0].fighter_id].name, 1, (255, 245, 130), (235, 165, 35));
        let n2 = FIGHTERS[self.fighters[1].fighter_id].name;
        draw_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 366 - (n2.len() as i32) * 6, by + 13, n2, 1, (255, 245, 130), (235, 165, 35));

        for m in 0..self.fighters[0].rounds_won.min(2) {
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 158 - (m as i32) * 10, by + 13, 7, 7, (255, 220, 45));
        }
        for m in 0..self.fighters[1].rounds_won.min(2) {
            put_block(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 218 + (m as i32) * 10, by + 13, 7, 7, (255, 220, 45));
        }
    }
}
