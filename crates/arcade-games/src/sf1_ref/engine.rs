#![allow(dead_code, unused_imports, clippy::all)]
//! Native Street Fighter arcade simulation & 384x224 4-layer RGBA hardware renderer.
//! Implements the complete 1987 Capcom Street Fighter tournament (Japan, USA, China,
//! England, Thailand -> 10 opponent stages + Bonus brick/board breaking stages + 2P Versus
//! Ryu vs Ken + Special Moves: Hadouken, Shoryuken, Tatsumaki Senpukyaku), without loading
//! any ROM files at build or runtime.

use crate::sf1_ref::assets::{
    char_to_tx_tile, sprite_palettes, stage_palettes, stamp_title_logo, title_palettes,
    tx_palettes, GfxAssets, SpriteRect, FIGHTER_SPRITES, SPR_BONUS_TILES_STACK, SPR_HADOUKEN_BALL,
    SPR_HADOUKEN_TRAIL, SPR_HIT_SPARK_LG, SPR_HIT_SPARK_SM, SPR_SHURIKEN_A, SPR_SHURIKEN_B,
    SPR_TIGER_SHOT_HI, SPR_TIGER_SHOT_LO,
};
use crate::sf1_ref::audio::{SfAudio, SoundEvent, SAMPLES_PER_FRAME};

pub const SCREEN_WIDTH: usize = 384;
pub const SCREEN_HEIGHT: usize = 224;
pub const FLOOR_Y: f32 = 208.0;
pub const MAX_HP: i32 = 128;

/// 8-way joystick + 6-button Capcom arcade layout for one player.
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
    pub fn any_attack(self) -> bool {
        self.lp || self.mp || self.hp || self.lk || self.mk || self.hk
    }

    pub fn any_punch(self) -> bool {
        self.lp || self.mp || self.hp
    }

    pub fn any_kick(self) -> bool {
        self.lk || self.mk || self.hk
    }
}

/// Complete cabinet input snapshot for one 60 Hz frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub p1: FighterPad,
    pub p2: FighterPad,
    pub start1: bool,
    pub start2: bool,
    pub coin1: bool,
    pub coin2: bool,
}

/// Top-level arcade state machine modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Attract,
    CountrySelect,
    VsIntro,
    RoundIntro,
    Fighting,
    RoundOver,
    BonusStage,
    ContinuePrompt,
    VictoryEnding,
    GameOver,
    NameEntry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Idle,
    WalkFwd,
    WalkBack,
    Crouch,
    Jump,
    BlockStand,
    BlockCrouch,
    PunchLight,
    PunchMed,
    PunchHeavy,
    KickLight,
    KickMed,
    KickHeavy,
    CrouchPunch,
    CrouchKick,
    JumpPunch,
    JumpKick,
    Hadouken,
    Shoryuken,
    Tatsumaki,
    HitStun,
    AirKnockback,
    KnockedDown,
    Victory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    Hadouken,
    Shuriken,
    TigerShotHigh,
    TigerShotLow,
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub owner: usize, // 0 = P1/left slot, 1 = P2/CPU slot
    pub kind: ProjectileKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub palette: u8,
    pub damage: i32,
    pub frame: u16,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct HitSpark {
    pub x: f32,
    pub y: f32,
    pub large: bool,
    pub timer: u8,
}

/// Ring buffer entry for motion special move detection (QCF / DP / QCB).
#[derive(Clone, Copy, Debug, Default)]
struct DirSample {
    rel_x: i8, // +1 = toward opponent, -1 = away, 0 = neutral
    rel_y: i8, // +1 = down, -1 = up, 0 = neutral
}

#[derive(Clone)]
pub struct FighterState {
    pub char_id: usize, // 0..12 index into FIGHTER_SPRITES
    pub is_cpu: bool,
    pub x: f32, // stage world X (`0.0 .. 624.0`, visible camera window is `384.0` wide)
    pub y: f32, // floor Y (`208.0` on ground, smaller when airborne)
    pub vx: f32,
    pub vy: f32,
    pub facing_right: bool,
    pub hp: i32,
    pub rounds_won: u8,
    pub action: ActionKind,
    pub action_timer: u16,
    pub action_total: u16,
    pub hit_registered: bool,
    pub invuln_timer: u8,
    pub anim_tick: u32,
    dir_hist: [DirSample; 24],
    dir_head: usize,
    ai_cooldown: u8,
}

impl FighterState {
    pub fn new(char_id: usize, x: f32, facing_right: bool, is_cpu: bool) -> Self {
        Self {
            char_id,
            is_cpu,
            x,
            y: FLOOR_Y,
            vx: 0.0,
            vy: 0.0,
            facing_right,
            hp: MAX_HP,
            rounds_won: 0,
            action: ActionKind::Idle,
            action_timer: 0,
            action_total: 0,
            hit_registered: false,
            invuln_timer: 0,
            anim_tick: 0,
            dir_hist: [DirSample::default(); 24],
            dir_head: 0,
            ai_cooldown: 15,
        }
    }

    pub fn airborne(&self) -> bool {
        self.y < FLOOR_Y - 0.5
    }

    fn push_dir(&mut self, pad: FighterPad) {
        let raw_x = i8::from(pad.right) - i8::from(pad.left);
        let rel_x = if self.facing_right { raw_x } else { -raw_x };
        let rel_y = i8::from(pad.down) - i8::from(pad.up);
        self.dir_head = (self.dir_head + 1) % self.dir_hist.len();
        self.dir_hist[self.dir_head] = DirSample { rel_x, rel_y };
    }

    /// Detects Shoryuken (`F, D, DF`), Hadouken (`D, DF, F`), or Tatsumaki (`D, DB, B`) in last 20 frames.
    fn detect_special(&self, punch: bool, kick: bool) -> Option<ActionKind> {
        if self.char_id > 1 {
            return None; // Special motion inputs belong to playable Ryu & Ken
        }
        // Chronological sequence of the last 20 samples
        let mut seq = [DirSample::default(); 20];
        let n = self.dir_hist.len();
        for (i, slot) in seq.iter_mut().enumerate() {
            let idx = (self.dir_head + n + 1 + i - 20) % n;
            *slot = self.dir_hist[idx];
        }

        if punch {
            // 1. Shoryuken (Dragon Punch): Forward -> Down -> Down-Forward
            let mut st = 0;
            for d in seq {
                match st {
                    0 if d.rel_x > 0 && d.rel_y == 0 => st = 1,
                    1 if d.rel_y > 0 && d.rel_x == 0 => st = 2,
                    2 if d.rel_x > 0 && d.rel_y > 0 => return Some(ActionKind::Shoryuken),
                    _ => {}
                }
            }
            // 2. Hadouken (Fireball): Down -> Down-Forward -> Forward
            let mut st = 0;
            for d in seq {
                match st {
                    0 if d.rel_y > 0 && d.rel_x == 0 => st = 1,
                    1 if d.rel_y > 0 && d.rel_x > 0 => st = 2,
                    2 if d.rel_x > 0 && d.rel_y == 0 => return Some(ActionKind::Hadouken),
                    _ => {}
                }
            }
        }

        if kick {
            // 3. Tatsumaki Senpukyaku (Hurricane Kick): Down -> Down-Back -> Back
            let mut st = 0;
            for d in seq {
                match st {
                    0 if d.rel_y > 0 && d.rel_x == 0 => st = 1,
                    1 if d.rel_y > 0 && d.rel_x < 0 => st = 2,
                    2 if d.rel_x < 0 && d.rel_y == 0 => return Some(ActionKind::Tatsumaki),
                    _ => {}
                }
            }
        }
        None
    }

    pub fn current_pose(&self) -> SpriteRect {
        let sp = &FIGHTER_SPRITES[self.char_id % FIGHTER_SPRITES.len()];
        match self.action {
            ActionKind::Idle => sp.idle[((self.anim_tick / 10) as usize) % 3],
            ActionKind::WalkFwd | ActionKind::WalkBack => {
                sp.walk[((self.anim_tick / 7) as usize) % 4]
            }
            ActionKind::Crouch => sp.crouch,
            ActionKind::Jump => {
                if self.vx.abs() < 0.25 {
                    // Straight vertical jump stays upright cleanly
                    sp.jump_up
                } else if self.vy.abs() < 4.4 {
                    // Diagonal jump somersault near apex (3-frame spin for Ryu & Ken!)
                    if self.char_id == 0 {
                        const RYU_SPIN: [SpriteRect; 3] = [
                            SpriteRect::with_offset(0x0129, 3, 3, 0, -24),
                            SpriteRect::with_offset(0x0159, 3, 3, 0, -24),
                            SpriteRect::with_offset(0x015c, 3, 3, 0, -24),
                        ];
                        RYU_SPIN[((self.anim_tick / 5) as usize) % 3]
                    } else if self.char_id == 1 {
                        const KEN_SPIN: [SpriteRect; 3] = [
                            SpriteRect::with_offset(0x0929, 3, 3, 0, -24),
                            SpriteRect::with_offset(0x0959, 3, 3, 0, -24),
                            SpriteRect::with_offset(0x095c, 3, 3, 0, -24),
                        ];
                        KEN_SPIN[((self.anim_tick / 5) as usize) % 3]
                    } else {
                        sp.jump_tuck[((self.anim_tick / 6) as usize) % 2]
                    }
                } else {
                    sp.jump_up
                }
            }
            ActionKind::BlockStand => sp.block_stand,
            ActionKind::BlockCrouch => sp.block_crouch,
            ActionKind::PunchLight => sp.punch_light,
            ActionKind::PunchMed => sp.punch_med,
            ActionKind::PunchHeavy => sp.punch_heavy,
            ActionKind::KickLight => sp.kick_light,
            ActionKind::KickMed => sp.kick_med,
            ActionKind::KickHeavy => sp.kick_heavy,
            ActionKind::CrouchPunch => sp.crouch_punch,
            ActionKind::CrouchKick => sp.crouch_kick,
            ActionKind::JumpPunch => sp.jump_punch,
            ActionKind::JumpKick => sp.jump_kick,
            ActionKind::Hadouken => {
                if self.action_timer + 10 > self.action_total {
                    sp.special_windup
                } else {
                    sp.special_active[((self.anim_tick / 6) as usize) % 2]
                }
            }
            ActionKind::Shoryuken => {
                if self.action_timer > self.action_total / 2 {
                    sp.shoryuken[0]
                } else {
                    sp.shoryuken[1]
                }
            }
            ActionKind::Tatsumaki => {
                if ((self.anim_tick / 4) & 1) == 0 {
                    sp.jump_kick
                } else {
                    sp.kick_heavy
                }
            }
            ActionKind::HitStun => sp.hit_stand,
            ActionKind::AirKnockback => sp.hit_air,
            ActionKind::KnockedDown => sp.ko_down,
            ActionKind::Victory => sp.victory[((self.anim_tick / 16) as usize) % 2],
        }
    }
}

/// Extracted authentic stage hardware FG/BG base scroll offsets & country palettes.
#[derive(Clone, Copy, Debug)]
pub struct StageDef {
    pub opponent_char_id: usize,
    pub country_idx: usize,
    pub country_name: &'static str,
    pub fg_base_scroll: u16,
    pub bg_base_scroll: u16,
}

pub const STAGES: [StageDef; 10] = [
    // Japan
    StageDef { opponent_char_id: 2,  country_idx: 0, country_name: "JAPAN",    fg_base_scroll: 0x1c80, bg_base_scroll: 0x1800 }, // Retsu
    StageDef { opponent_char_id: 3,  country_idx: 0, country_name: "JAPAN",    fg_base_scroll: 0x1f80, bg_base_scroll: 0x2180 }, // Geki
    // USA
    StageDef { opponent_char_id: 4,  country_idx: 1, country_name: "USA",      fg_base_scroll: 0x2400, bg_base_scroll: 0x2b00 }, // Joe
    StageDef { opponent_char_id: 5,  country_idx: 1, country_name: "USA",      fg_base_scroll: 0x2700, bg_base_scroll: 0x3480 }, // Mike
    // China
    StageDef { opponent_char_id: 6,  country_idx: 2, country_name: "CHINA",    fg_base_scroll: 0x2b80, bg_base_scroll: 0x3e00 }, // Lee
    StageDef { opponent_char_id: 7,  country_idx: 2, country_name: "CHINA",    fg_base_scroll: 0x2e80, bg_base_scroll: 0x4780 }, // Gen
    // England
    StageDef { opponent_char_id: 8,  country_idx: 3, country_name: "ENGLAND",  fg_base_scroll: 0x3300, bg_base_scroll: 0x5100 }, // Birdie
    StageDef { opponent_char_id: 9,  country_idx: 3, country_name: "ENGLAND",  fg_base_scroll: 0x3600, bg_base_scroll: 0x5a80 }, // Eagle
    // Thailand (Final Bosses)
    StageDef { opponent_char_id: 10, country_idx: 4, country_name: "THAILAND", fg_base_scroll: 0x3a80, bg_base_scroll: 0x6400 }, // Adon
    StageDef { opponent_char_id: 11, country_idx: 4, country_name: "THAILAND", fg_base_scroll: 0x3d80, bg_base_scroll: 0x6d80 }, // Sagat
];

/// Frame duration for each of the 4 authentic Street Fighter attract-mode phases:
/// 0 = Brick Wall Punch-Through Intro, 1 = Black Title Screen, 2 = Ranking Best 10, 3 = Live AI Demo Fight.
const ATTRACT_PHASE_DURATIONS: [u32; 4] = [210, 240, 220, 460];

/// Stage indices cycled during the Attract Mode live AI vs AI demo fights.
const ATTRACT_DEMO_STAGES: [usize; 5] = [0, 2, 4, 6, 9]; // Japan/Retsu, USA/Joe, China/Lee, England/Birdie, Thailand/Sagat

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub score: u32,
}

/// Complete standalone Street Fighter arcade engine.
pub struct StreetFighterGame {
    pub gfx: GfxAssets,
    pub audio: SfAudio,
    pub framebuffer: Vec<u8>, // 384 * 224 * 4 RGBA
    pub audio_samples: [f32; SAMPLES_PER_FRAME],
    pub tx_vram: [u16; 64 * 32],

    pub free_play: bool,
    pub credits: u8,
    pub mode: GameMode,
    pub mode_timer: u32,
    pub attract_phase: u8,
    pub attract_cycle: usize,
    pub frame_count: u64,
    pub versus_2p: bool,
    pub human_side: usize, // 0 = Ryu (P1), 1 = Ken (P2)

    pub p1_score: u32,
    pub p2_score: u32,
    pub high_score: u32,
    pub leaderboard: [HighScoreEntry; 5],
    pub name_entry_initials: [char; 3],
    pub name_entry_pos: usize,

    pub selected_country: usize, // 0..4 (Japan, USA, China, England)
    pub stage_order: [usize; 10],
    pub stage_progress: usize, // 0..10
    pub current_stage_idx: usize,
    pub round_number: u8,
    pub round_time_bcd: u8, // 99 down to 0
    pub round_subframes: u8,
    pub hitstop_frames: u8,
    pub camera_x: f32, // 0.0 .. 240.0 (centered starts at 120.0 -> +0x00c0 hardware scroll!)

    pub fighters: [FighterState; 2],
    pub projectiles: Vec<Projectile>,
    pub sparks: Vec<HitSpark>,

    // Bonus brick-breaking state
    pub bonus_meter: f32,
    pub bonus_meter_rising: bool,
    pub bonus_locked: bool,
    pub bonus_broken_level: usize, // 0..4

    prev_inputs: GameInputs,
    rng_state: u32,
}

impl StreetFighterGame {
    pub fn new(free_play: bool) -> Self {
        let gfx = GfxAssets::new();
        let audio = SfAudio::new();
        let leaderboard = [
            HighScoreEntry { initials: ['R', 'Y', 'U'], score: 150_000 },
            HighScoreEntry { initials: ['K', 'E', 'N'], score: 120_000 },
            HighScoreEntry { initials: ['S', 'G', 'T'], score: 100_000 },
            HighScoreEntry { initials: ['A', 'D', 'N'], score: 80_000 },
            HighScoreEntry { initials: ['G', 'E', 'N'], score: 50_000 },
        ];

        let mut game = Self {
            gfx,
            audio,
            framebuffer: vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            audio_samples: [0.0; SAMPLES_PER_FRAME],
            tx_vram: [0x103c; 64 * 32],
            free_play,
            credits: 0,
            mode: GameMode::Attract,
            mode_timer: 0,
            attract_phase: 0,
            attract_cycle: 0,
            frame_count: 0,
            versus_2p: false,
            human_side: 0,
            p1_score: 0,
            p2_score: 0,
            high_score: 150_000,
            leaderboard,
            name_entry_initials: ['A', 'A', 'A'],
            name_entry_pos: 0,
            selected_country: 0,
            stage_order: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
            stage_progress: 0,
            current_stage_idx: 0,
            round_number: 1,
            round_time_bcd: 99,
            round_subframes: 0,
            hitstop_frames: 0,
            camera_x: 192.0,
            fighters: [
                FighterState::new(0, 232.0, true, false),
                FighterState::new(2, 392.0, false, true),
            ],
            projectiles: Vec::new(),
            sparks: Vec::new(),
            bonus_meter: 0.0,
            bonus_meter_rising: true,
            bonus_locked: false,
            bonus_broken_level: 0,
            prev_inputs: GameInputs::default(),
            rng_state: 0x5346_3139,
        };
        game.render();
        game
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.mode_timer = 0;
        self.attract_phase = 0;
        self.versus_2p = false;
        self.projectiles.clear();
        self.sparks.clear();
        self.audio.trigger(SoundEvent::StopAll);
        self.render();
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x
    }

    fn can_spend_credit(&self, needed: u8) -> bool {
        self.free_play || self.credits >= needed
    }

    fn spend_credit(&mut self, needed: u8) {
        if !self.free_play {
            self.credits = self.credits.saturating_sub(needed);
        }
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        let prev = self.prev_inputs;
        self.frame_count = self.frame_count.wrapping_add(1);
        self.mode_timer = self.mode_timer.wrapping_add(1);

        // Edge-triggered coin insertion
        let coin1_edge = inputs.coin1 && !prev.coin1;
        let coin2_edge = inputs.coin2 && !prev.coin2;
        if coin1_edge || coin2_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.audio.trigger(SoundEvent::Coin);
        }

        let start1_edge = inputs.start1 && !prev.start1;
        let start2_edge = inputs.start2 && !prev.start2;

        // Global 2P Challenger Join-In during 1P campaign!
        if self.mode == GameMode::Fighting && !self.versus_2p {
            if (self.human_side == 0 && start2_edge && self.can_spend_credit(1))
                || (self.human_side == 1 && start1_edge && self.can_spend_credit(1))
            {
                self.spend_credit(1);
                self.start_versus_match();
                self.prev_inputs = inputs;
                self.audio.render_frame(&mut self.audio_samples);
                self.render();
                return;
            }
        }

        match self.mode {
            GameMode::Attract => {
                self.step_attract(start1_edge, start2_edge);
            }
            GameMode::CountrySelect => {
                self.step_country_select(inputs, prev);
            }
            GameMode::VsIntro => {
                if self.mode_timer >= 135
                    || (self.mode_timer > 25
                        && (self.edge_any_attack(inputs.p1, prev.p1)
                            || self.edge_any_attack(inputs.p2, prev.p2)
                            || start1_edge
                            || start2_edge))
                {
                    self.begin_round();
                }
            }
            GameMode::RoundIntro => {
                if self.mode_timer == 65 {
                    self.audio.trigger(SoundEvent::VoiceFight);
                }
                if self.mode_timer >= 100 {
                    self.mode = GameMode::Fighting;
                    self.mode_timer = 0;
                    self.audio.trigger(SoundEvent::StageBgm(self.current_stage_idx));
                }
            }
            GameMode::Fighting => {
                self.step_fighting(inputs, prev);
            }
            GameMode::RoundOver => {
                self.step_round_over();
            }
            GameMode::BonusStage => {
                self.step_bonus_stage(inputs, prev);
            }
            GameMode::ContinuePrompt => {
                if (start1_edge || start2_edge) && self.can_spend_credit(1) {
                    self.spend_credit(1);
                    self.audio.trigger(SoundEvent::Confirm);
                    self.fighters[0].rounds_won = 0;
                    self.fighters[1].rounds_won = 0;
                    self.round_number = 1;
                    self.enter_vs_intro();
                } else if self.mode_timer >= 600 {
                    self.enter_game_over_or_name_entry();
                }
            }
            GameMode::VictoryEnding => {
                if self.mode_timer >= 360 || (self.mode_timer > 45 && (start1_edge || start2_edge)) {
                    self.enter_game_over_or_name_entry();
                }
            }
            GameMode::NameEntry => {
                self.step_name_entry(inputs, prev);
            }
            GameMode::GameOver => {
                if self.mode_timer >= 200 || start1_edge || start2_edge {
                    self.mode = GameMode::Attract;
                    self.mode_timer = 0;
                    self.audio.trigger(SoundEvent::StopAll);
                }
            }
        }

        if self.p1_score > self.high_score {
            self.high_score = self.p1_score;
        }
        if self.p2_score > self.high_score {
            self.high_score = self.p2_score;
        }

        self.prev_inputs = inputs;
        self.audio.render_frame(&mut self.audio_samples);
        self.render();
    }

    fn edge_any_attack(&self, cur: FighterPad, prev: FighterPad) -> bool {
        (cur.lp && !prev.lp)
            || (cur.mp && !prev.mp)
            || (cur.hp && !prev.hp)
            || (cur.lk && !prev.lk)
            || (cur.mk && !prev.mk)
            || (cur.hk && !prev.hk)
    }

    fn step_attract(&mut self, start1_edge: bool, start2_edge: bool) {
        if start1_edge && start2_edge && self.can_spend_credit(2) {
            self.spend_credit(2);
            self.start_versus_match();
            return;
        } else if start1_edge && self.can_spend_credit(1) {
            self.spend_credit(1);
            self.begin_1p_campaign(0);
            return;
        } else if start2_edge && self.can_spend_credit(1) {
            self.spend_credit(1);
            self.start_versus_match();
            return;
        }

        let phase = usize::from(self.attract_phase).min(ATTRACT_PHASE_DURATIONS.len() - 1);

        // Phase 0: brick wall punch-through crash SFX
        if phase == 0 && self.mode_timer == 56 {
            self.audio.trigger(SoundEvent::BonusBreak);
        }

        // Phase 3: live AI vs AI demo fight
        if phase == 3 {
            if self.mode_timer == 1 {
                self.setup_attract_demo();
            } else if self.mode_timer == 20 {
                self.audio.trigger(SoundEvent::VoiceFight);
            } else if self.mode_timer > 35 {
                self.step_attract_demo_combat();
            }
        }

        if self.mode_timer >= ATTRACT_PHASE_DURATIONS[phase] {
            self.mode_timer = 0;
            self.attract_phase = (self.attract_phase + 1) % (ATTRACT_PHASE_DURATIONS.len() as u8);
            if self.attract_phase == 0 {
                self.attract_cycle = self.attract_cycle.wrapping_add(1);
            }
            if self.attract_phase != 3 {
                self.projectiles.clear();
                self.sparks.clear();
            }
        }
    }

    fn setup_attract_demo(&mut self) {
        let stg_idx = ATTRACT_DEMO_STAGES[self.attract_cycle % ATTRACT_DEMO_STAGES.len()];
        self.current_stage_idx = stg_idx;
        let opp_id = STAGES[stg_idx].opponent_char_id;
        self.fighters = [
            FighterState::new(0, 224.0, true, true),      // CPU Ryu
            FighterState::new(opp_id, 400.0, false, true), // CPU Opponent
        ];
        self.round_time_bcd = 99;
        self.round_subframes = 0;
        self.hitstop_frames = 0;
        self.camera_x = 120.0;
        self.projectiles.clear();
        self.sparks.clear();
    }

    fn step_attract_demo_combat(&mut self) {
        // Keep demo fight lively inside GameMode::Attract without triggering RoundOver
        self.fighters[0].hp = self.fighters[0].hp.max(36);
        self.fighters[1].hp = self.fighters[1].hp.max(36);
        self.round_time_bcd = self.round_time_bcd.max(10);
        let dummy = GameInputs::default();
        self.step_fighting(dummy, dummy);
        self.mode = GameMode::Attract;
        self.fighters[0].hp = self.fighters[0].hp.max(24);
        self.fighters[1].hp = self.fighters[1].hp.max(24);
    }

    fn begin_1p_campaign(&mut self, human_side: usize) {
        self.versus_2p = false;
        self.human_side = human_side & 1;
        if self.human_side == 0 {
            self.p1_score = 0;
        } else {
            self.p2_score = 0;
        }
        self.selected_country = 0;
        self.stage_progress = 0;
        self.mode = GameMode::CountrySelect;
        self.mode_timer = 0;
        self.audio.trigger(SoundEvent::Confirm);
        self.audio.trigger(SoundEvent::CountrySelectBgm);
    }

    pub fn start_versus_match(&mut self) {
        self.versus_2p = true;
        self.current_stage_idx = (self.next_rand() as usize) % 10;
        self.round_number = 1;
        self.fighters[0] = FighterState::new(0, 232.0, true, false);
        self.fighters[1] = FighterState::new(1, 392.0, false, false);
        self.enter_vs_intro();
    }

    fn step_country_select(&mut self, inputs: GameInputs, prev: GameInputs) {
        let pad = if self.human_side == 0 { inputs.p1 } else { inputs.p2 };
        let ppad = if self.human_side == 0 { prev.p1 } else { prev.p2 };
        let start_edge = (inputs.start1 && !prev.start1) || (inputs.start2 && !prev.start2);

        // 2x2 flag layout: 0=Japan (Top-Left), 1=USA (Top-Right), 2=England (Bot-Left), 3=China (Bot-Right)
        if (pad.left && !ppad.left) || (pad.right && !ppad.right) {
            self.selected_country ^= 1;
            self.audio.trigger(SoundEvent::CursorMove);
        }
        if (pad.up && !ppad.up) || (pad.down && !ppad.down) {
            self.selected_country ^= 2;
            self.audio.trigger(SoundEvent::CursorMove);
        }

        if self.edge_any_attack(pad, ppad) || start_edge || self.mode_timer >= 420 {
            // Map visual flag slot (0=Japan, 1=USA, 2=England, 3=China) to STAGES country index (0=Japan, 1=USA, 2=China, 3=England)
            let start_country = match self.selected_country & 3 {
                0 => 0, // Japan
                1 => 1, // USA
                2 => 3, // England
                _ => 2, // China
            };
            self.audio.trigger(SoundEvent::VoiceCountry(start_country));
            let mut order = [0usize; 10];
            let mut k = 0;
            for c_off in 0..4 {
                let c = (start_country + c_off) % 4;
                order[k] = c * 2;
                order[k + 1] = c * 2 + 1;
                k += 2;
            }
            // Final Thailand bosses: Adon (8) & Sagat (9)
            order[8] = 8;
            order[9] = 9;
            self.stage_order = order;
            self.stage_progress = 0;
            self.setup_campaign_stage();
        }
    }

    fn setup_campaign_stage(&mut self) {
        self.current_stage_idx = self.stage_order[self.stage_progress.min(9)];
        let opp_char = STAGES[self.current_stage_idx].opponent_char_id;
        let player_char = if self.human_side == 0 { 0 } else { 1 };
        self.round_number = 1;
        self.fighters[0] = FighterState::new(player_char, 232.0, true, false);
        self.fighters[1] = FighterState::new(opp_char, 392.0, false, true);
        self.enter_vs_intro();
    }

    fn enter_vs_intro(&mut self) {
        self.mode = GameMode::VsIntro;
        self.mode_timer = 0;
        self.projectiles.clear();
        self.sparks.clear();
        self.audio.trigger(SoundEvent::VsBgm);
    }

    pub fn begin_round(&mut self) {
        self.mode = GameMode::RoundIntro;
        self.mode_timer = 0;
        self.round_time_bcd = 99;
        self.round_subframes = 0;
        self.hitstop_frames = 0;
        self.camera_x = 120.0;
        self.projectiles.clear();
        self.sparks.clear();

        let p0_wins = self.fighters[0].rounds_won;
        let p1_wins = self.fighters[1].rounds_won;
        let c0 = self.fighters[0].char_id;
        let c1 = self.fighters[1].char_id;
        let cpu0 = self.fighters[0].is_cpu;
        let cpu1 = self.fighters[1].is_cpu;

        self.fighters[0] = FighterState::new(c0, 224.0, true, cpu0);
        self.fighters[0].rounds_won = p0_wins;
        self.fighters[1] = FighterState::new(c1, 400.0, false, cpu1);
        self.fighters[1].rounds_won = p1_wins;

        self.audio.trigger(SoundEvent::StopAll);
        self.audio.trigger(SoundEvent::VoiceRound(self.round_number));
    }

    fn step_fighting(&mut self, inputs: GameInputs, prev: GameInputs) {
        // Decay hit sparks
        for sp in &mut self.sparks {
            sp.timer = sp.timer.saturating_sub(1);
        }
        self.sparks.retain(|s| s.timer > 0);

        if self.hitstop_frames > 0 {
            self.hitstop_frames -= 1;
            return;
        }

        // Round timer countdown (1 tick every 42 frames, matching arcade 100-count pace)
        self.round_subframes += 1;
        if self.round_subframes >= 42 {
            self.round_subframes = 0;
            if self.round_time_bcd > 0 {
                self.round_time_bcd -= 1;
            }
        }

        // Build per-slot controller inputs (CPU AI if is_cpu)
        let pad0 = if self.fighters[0].is_cpu {
            self.compute_ai_pad(0)
        } else if !self.versus_2p && self.human_side == 1 {
            inputs.p2
        } else {
            inputs.p1
        };
        let ppad0 = if self.fighters[0].is_cpu {
            FighterPad::default()
        } else if !self.versus_2p && self.human_side == 1 {
            prev.p2
        } else {
            prev.p1
        };

        let pad1 = if self.fighters[1].is_cpu {
            self.compute_ai_pad(1)
        } else {
            inputs.p2
        };
        let ppad1 = if self.fighters[1].is_cpu {
            FighterPad::default()
        } else {
            prev.p2
        };

        // Auto-face each other when on the ground and idle/walking/crouching
        let x0 = self.fighters[0].x;
        let x1 = self.fighters[1].x;
        if !self.fighters[0].airborne()
            && matches!(
                self.fighters[0].action,
                ActionKind::Idle | ActionKind::WalkFwd | ActionKind::WalkBack | ActionKind::Crouch
            )
        {
            self.fighters[0].facing_right = x0 <= x1;
        }
        if !self.fighters[1].airborne()
            && matches!(
                self.fighters[1].action,
                ActionKind::Idle | ActionKind::WalkFwd | ActionKind::WalkBack | ActionKind::Crouch
            )
        {
            self.fighters[1].facing_right = x1 < x0;
        }

        self.update_single_fighter(0, pad0, ppad0);
        self.update_single_fighter(1, pad1, ppad1);

        // Pushbox separation so fighters don't overlap horizontally
        let dx = self.fighters[1].x - self.fighters[0].x;
        let min_sep = 38.0;
        if dx.abs() < min_sep
            && (self.fighters[0].y - self.fighters[1].y).abs() < 56.0
            && self.fighters[0].action != ActionKind::Tatsumaki
            && self.fighters[1].action != ActionKind::Tatsumaki
        {
            let push = (min_sep - dx.abs()) * 0.5;
            if self.fighters[0].x <= self.fighters[1].x {
                self.fighters[0].x -= push;
                self.fighters[1].x += push;
            } else {
                self.fighters[0].x += push;
                self.fighters[1].x -= push;
            }
        }

        // Clamp fighters within stage arena & camera bounds (`0..624`, max 332 px apart)
        for i in 0..2 {
            self.fighters[i].x = self.fighters[i].x.clamp(32.0, 592.0);
        }
        let span = self.fighters[1].x - self.fighters[0].x;
        if span.abs() > 332.0 {
            let mid = (self.fighters[0].x + self.fighters[1].x) * 0.5;
            let half = 166.0;
            if self.fighters[0].x < self.fighters[1].x {
                self.fighters[0].x = mid - half;
                self.fighters[1].x = mid + half;
            } else {
                self.fighters[1].x = mid - half;
                self.fighters[0].x = mid + half;
            }
        }

        // Smooth camera tracking centered between the two fighters (`0.0 .. 240.0`)
        let target_cam = (((self.fighters[0].x + self.fighters[1].x) * 0.5)
            - (SCREEN_WIDTH as f32 * 0.5))
            .clamp(0.0, 240.0);
        self.camera_x += (target_cam - self.camera_x) * 0.25;

        // Update projectiles & projectile-vs-projectile / projectile-vs-fighter collisions
        self.update_projectiles();

        // Check melee attack hitboxes
        self.resolve_melee_hits(0, 1, pad1);
        self.resolve_melee_hits(1, 0, pad0);

        // Check KO or Time Over
        if self.fighters[0].hp <= 0 || self.fighters[1].hp <= 0 || self.round_time_bcd == 0 {
            self.finish_round();
        }
    }

    fn compute_ai_pad(&mut self, slot: usize) -> FighterPad {
        let opp = 1 - slot;
        let me_x = self.fighters[slot].x;
        let opp_x = self.fighters[opp].x;
        let dist = (opp_x - me_x).abs();
        let opp_attacking = matches!(
            self.fighters[opp].action,
            ActionKind::PunchLight
                | ActionKind::PunchMed
                | ActionKind::PunchHeavy
                | ActionKind::KickLight
                | ActionKind::KickMed
                | ActionKind::KickHeavy
                | ActionKind::Hadouken
                | ActionKind::Shoryuken
                | ActionKind::Tatsumaki
        );
        let toward_right = opp_x > me_x;
        let mut pad = FighterPad::default();

        if self.fighters[slot].ai_cooldown > 0 {
            self.fighters[slot].ai_cooldown -= 1;
            // Maintain guard or spacing during cooldown
            if opp_attacking && dist < 115.0 && (self.next_rand() % 100) < 55 {
                if toward_right {
                    pad.left = true;
                } else {
                    pad.right = true;
                }
                return pad;
            }
            if dist > 92.0 {
                if toward_right {
                    pad.right = true;
                } else {
                    pad.left = true;
                }
            }
            return pad;
        }

        let r = self.next_rand() % 100;
        let difficulty_bonus = (self.stage_progress * 4) as u32;
        self.fighters[slot].ai_cooldown = (20u32.saturating_sub(self.stage_progress as u32)).max(7) as u8;

        // Guard incoming attacks or projectiles
        let incoming_proj = self
            .projectiles
            .iter()
            .any(|p| p.active && p.owner == opp && (p.x - me_x).abs() < 85.0);
        if (opp_attacking || incoming_proj) && r < 40 + difficulty_bonus {
            if incoming_proj && r % 2 == 0 {
                pad.up = true;
                if toward_right {
                    pad.right = true;
                } else {
                    pad.left = true;
                }
            } else if toward_right {
                pad.left = true;
            } else {
                pad.right = true;
            }
            return pad;
        }

        let char_id = self.fighters[slot].char_id;
        // Ranged projectile users: Geki (3 = Shuriken), Sagat (11 = Tiger Shot)
        if (char_id == 3 || char_id == 11) && dist > 110.0 && r < 48 {
            pad.hp = true;
            return pad;
        }

        if dist <= 74.0 {
            match r % 7 {
                0 => pad.lp = true,
                1 => pad.mp = true,
                2 => pad.hp = true,
                3 => pad.lk = true,
                4 => pad.mk = true,
                5 => {
                    pad.down = true;
                    pad.mk = true;
                }
                _ => pad.hk = true,
            }
        } else if dist <= 130.0 && r < 30 {
            pad.up = true;
            if toward_right {
                pad.right = true;
            } else {
                pad.left = true;
            }
            pad.mk = true;
        } else if toward_right {
            pad.right = true;
        } else {
            pad.left = true;
        }
        pad
    }

    fn update_single_fighter(&mut self, slot: usize, pad: FighterPad, prev_pad: FighterPad) {
        self.fighters[slot].anim_tick = self.fighters[slot].anim_tick.wrapping_add(1);
        if self.fighters[slot].invuln_timer > 0 {
            self.fighters[slot].invuln_timer -= 1;
        }
        self.fighters[slot].push_dir(pad);

        let punch_edge = (pad.lp && !prev_pad.lp) || (pad.mp && !prev_pad.mp) || (pad.hp && !prev_pad.hp);
        let kick_edge = (pad.lk && !prev_pad.lk) || (pad.mk && !prev_pad.mk) || (pad.hk && !prev_pad.hk);
        let is_cpu = self.fighters[slot].is_cpu;
        let punch_trig = if is_cpu { pad.any_punch() } else { punch_edge };
        let kick_trig = if is_cpu { pad.any_kick() } else { kick_edge };

        // Ongoing timed actions (attacks, specials, hitstun, knockdown)
        if self.fighters[slot].action_timer > 0 {
            self.fighters[slot].action_timer -= 1;
            let act = self.fighters[slot].action;

            // Spawn projectile at windup->active frame!
            if act == ActionKind::Hadouken && self.fighters[slot].action_timer == 20 {
                self.spawn_fighter_projectile(slot);
            }

            // Airborne jump attacks allowed mid-jump!
            if act == ActionKind::Jump && self.fighters[slot].airborne() {
                if punch_trig {
                    self.fighters[slot].action = ActionKind::JumpPunch;
                    self.fighters[slot].hit_registered = false;
                    self.audio.trigger(SoundEvent::SwingLight);
                } else if kick_trig {
                    self.fighters[slot].action = ActionKind::JumpKick;
                    self.fighters[slot].hit_registered = false;
                    self.audio.trigger(SoundEvent::SwingHeavy);
                }
            }

            // Physics integration while airborne or moving special
            self.integrate_fighter_physics(slot);

            if self.fighters[slot].action_timer == 0 && !self.fighters[slot].airborne() {
                if self.fighters[slot].action == ActionKind::KnockedDown && self.fighters[slot].hp <= 0 {
                    self.fighters[slot].action_timer = 1;
                } else {
                    self.fighters[slot].action = ActionKind::Idle;
                    self.fighters[slot].vx = 0.0;
                }
            }
            return;
        }

        if self.fighters[slot].airborne() {
            self.integrate_fighter_physics(slot);
            return;
        }

        // Ground neutral / walk / crouch -> check special move motion first!
        if punch_trig || kick_trig {
            if let Some(spec) = self.fighters[slot].detect_special(punch_trig, kick_trig) {
                self.start_special_move(slot, spec);
                return;
            }
            // CPU ranged special for Geki / Sagat
            let cid = self.fighters[slot].char_id;
            if is_cpu && (cid == 3 || cid == 11) && pad.hp && !self.has_own_projectile(slot) {
                self.start_special_move(slot, ActionKind::Hadouken);
                return;
            }
        }

        // Normal attacks (crouching vs standing, 6 buttons: LP, MP, HP, LK, MK, HK)
        if punch_trig || kick_trig {
            if pad.down {
                if punch_trig {
                    self.start_attack(slot, ActionKind::CrouchPunch, 18, false);
                } else {
                    self.start_attack(slot, ActionKind::CrouchKick, 22, true);
                }
            } else if (pad.hp && !prev_pad.hp) || (is_cpu && pad.hp) {
                self.start_attack(slot, ActionKind::PunchHeavy, 26, true);
            } else if (pad.mp && !prev_pad.mp) || (is_cpu && pad.mp) {
                self.start_attack(slot, ActionKind::PunchMed, 20, false);
            } else if (pad.lp && !prev_pad.lp) || (is_cpu && pad.lp) {
                self.start_attack(slot, ActionKind::PunchLight, 14, false);
            } else if (pad.hk && !prev_pad.hk) || (is_cpu && pad.hk) {
                self.start_attack(slot, ActionKind::KickHeavy, 28, true);
            } else if (pad.mk && !prev_pad.mk) || (is_cpu && pad.mk) {
                self.start_attack(slot, ActionKind::KickMed, 22, false);
            } else {
                self.start_attack(slot, ActionKind::KickLight, 16, false);
            }
            return;
        }

        // Jump initiation
        if pad.up {
            let move_dir = f32::from(i8::from(pad.right) - i8::from(pad.left));
            self.fighters[slot].vx = move_dir * 2.7;
            self.fighters[slot].vy = -8.4;
            self.fighters[slot].y -= 1.0;
            self.fighters[slot].action = ActionKind::Jump;
            self.fighters[slot].action_timer = 38;
            self.fighters[slot].action_total = 38;
            self.fighters[slot].hit_registered = false;
            return;
        }

        if pad.down {
            self.fighters[slot].vx = 0.0;
            self.fighters[slot].action = ActionKind::Crouch;
            return;
        }

        let raw_dx = i8::from(pad.right) - i8::from(pad.left);
        if raw_dx != 0 {
            let fwd = (raw_dx > 0 && self.fighters[slot].facing_right)
                || (raw_dx < 0 && !self.fighters[slot].facing_right);
            let speed = if fwd { 2.1 } else { 1.75 };
            self.fighters[slot].x += f32::from(raw_dx) * speed;
            self.fighters[slot].action = if fwd {
                ActionKind::WalkFwd
            } else {
                ActionKind::WalkBack
            };
        } else {
            self.fighters[slot].vx = 0.0;
            self.fighters[slot].action = ActionKind::Idle;
        }
    }

    fn start_attack(&mut self, slot: usize, kind: ActionKind, frames: u16, heavy: bool) {
        self.fighters[slot].action = kind;
        self.fighters[slot].action_timer = frames;
        self.fighters[slot].action_total = frames;
        self.fighters[slot].hit_registered = false;
        self.fighters[slot].vx = 0.0;
        self.audio.trigger(if heavy {
            SoundEvent::SwingHeavy
        } else {
            SoundEvent::SwingLight
        });
    }

    fn has_own_projectile(&self, slot: usize) -> bool {
        self.projectiles.iter().any(|p| p.active && p.owner == slot)
    }

    fn start_special_move(&mut self, slot: usize, spec: ActionKind) {
        let dir = if self.fighters[slot].facing_right { 1.0 } else { -1.0 };
        match spec {
            ActionKind::Hadouken => {
                if self.has_own_projectile(slot) {
                    self.start_attack(slot, ActionKind::PunchHeavy, 24, true);
                    return;
                }
                self.fighters[slot].action = ActionKind::Hadouken;
                self.fighters[slot].action_timer = 32;
                self.fighters[slot].action_total = 32;
                self.fighters[slot].hit_registered = true;
                self.fighters[slot].vx = 0.0;
                if self.fighters[slot].char_id <= 1 {
                    self.audio.trigger(SoundEvent::VoiceHadouken);
                } else {
                    self.audio.trigger(SoundEvent::FighterGrunt(true));
                }
            }
            ActionKind::Shoryuken => {
                self.fighters[slot].action = ActionKind::Shoryuken;
                self.fighters[slot].action_timer = 34;
                self.fighters[slot].action_total = 34;
                self.fighters[slot].hit_registered = false;
                self.fighters[slot].invuln_timer = 14;
                self.fighters[slot].vx = dir * 2.2;
                self.fighters[slot].vy = -8.8;
                self.fighters[slot].y -= 1.0;
                self.audio.trigger(SoundEvent::VoiceShoryuken);
            }
            ActionKind::Tatsumaki => {
                self.fighters[slot].action = ActionKind::Tatsumaki;
                self.fighters[slot].action_timer = 36;
                self.fighters[slot].action_total = 36;
                self.fighters[slot].hit_registered = false;
                self.fighters[slot].vx = dir * 3.6;
                self.fighters[slot].vy = -4.2;
                self.fighters[slot].y -= 1.0;
                self.audio.trigger(SoundEvent::VoiceTatsumaki);
            }
            _ => {}
        }
    }

    fn spawn_fighter_projectile(&mut self, slot: usize) {
        let rand_bit = self.next_rand() & 1;
        let char_id = self.fighters[slot].char_id;
        let fx = self.fighters[slot].x;
        let fy = self.fighters[slot].y;
        let dir = if self.fighters[slot].facing_right {
            1.0
        } else {
            -1.0
        };
        let (kind, palette, speed, y_off, dmg) = match char_id {
            3 => (ProjectileKind::Shuriken, 2, 4.8, -56.0, 18),
            11 => {
                let low = rand_bit == 1;
                (
                    if low {
                        ProjectileKind::TigerShotLow
                    } else {
                        ProjectileKind::TigerShotHigh
                    },
                    11,
                    5.2,
                    if low { -34.0 } else { -68.0 },
                    34,
                )
            }
            _ => (
                ProjectileKind::Hadouken,
                char_id as u8, // Pal 0 (blue/cyan) for Ryu, Pal 1 (red/gold) for Ken
                4.6,
                -54.0,
                36, // Authentic SF1 massive special damage!
            ),
        };
        self.projectiles.push(Projectile {
            owner: slot,
            kind,
            x: fx + dir * 34.0,
            y: fy + y_off,
            vx: dir * speed,
            palette,
            damage: dmg,
            frame: 0,
            active: true,
        });
    }

    fn integrate_fighter_physics(&mut self, slot: usize) {
        let f = &mut self.fighters[slot];
        f.x += f.vx;
        if f.airborne() || f.vy < 0.0 {
            f.y += f.vy;
            let gravity = if f.action == ActionKind::Tatsumaki && f.action_timer > 10 {
                0.23
            } else {
                0.48
            };
            f.vy += gravity;
            if f.y >= FLOOR_Y {
                f.y = FLOOR_Y;
                f.vy = 0.0;
                f.vx = 0.0;
                if matches!(
                    f.action,
                    ActionKind::Jump
                        | ActionKind::JumpPunch
                        | ActionKind::JumpKick
                        | ActionKind::Shoryuken
                        | ActionKind::Tatsumaki
                ) {
                    f.action = ActionKind::Idle;
                    f.action_timer = 0;
                } else if f.action == ActionKind::AirKnockback {
                    f.action = ActionKind::KnockedDown;
                    f.action_timer = 32;
                    f.action_total = 32;
                    self.audio.trigger(SoundEvent::Knockdown);
                }
            }
        } else if matches!(f.action, ActionKind::HitStun | ActionKind::BlockStand | ActionKind::BlockCrouch) {
            f.vx *= 0.82;
        }
    }

    fn attack_spec(action: ActionKind) -> Option<(f32, f32, i32, bool, bool)> {
        // Returns (reach_px, hit_y_offset, damage, is_low, causes_knockdown)
        match action {
            ActionKind::PunchLight => Some((54.0, -64.0, 10, false, false)),
            ActionKind::PunchMed => Some((64.0, -64.0, 16, false, false)),
            ActionKind::PunchHeavy => Some((76.0, -66.0, 24, false, false)),
            ActionKind::KickLight => Some((60.0, -50.0, 12, false, false)),
            ActionKind::KickMed => Some((74.0, -58.0, 18, false, false)),
            ActionKind::KickHeavy => Some((82.0, -68.0, 26, false, true)),
            ActionKind::CrouchPunch => Some((62.0, -38.0, 14, false, false)),
            ActionKind::CrouchKick => Some((76.0, -18.0, 18, true, true)),
            ActionKind::JumpPunch => Some((58.0, -44.0, 18, false, false)),
            ActionKind::JumpKick => Some((74.0, -36.0, 22, false, false)),
            ActionKind::Shoryuken => Some((58.0, -76.0, 42, false, true)),
            ActionKind::Tatsumaki => Some((66.0, -52.0, 32, false, true)),
            _ => None,
        }
    }

    fn resolve_melee_hits(&mut self, atk_slot: usize, def_slot: usize, def_pad: FighterPad) {
        if self.fighters[atk_slot].hit_registered {
            return;
        }
        let act = self.fighters[atk_slot].action;
        let Some((reach, hit_y_off, base_dmg, is_low, knockdown)) = Self::attack_spec(act) else {
            return;
        };

        // Active hitbox window is middle 55% of attack frames (or continuous during JumpPunch/JumpKick/Shoryuken/Tatsumaki)
        let timer = self.fighters[atk_slot].action_timer;
        let total = self.fighters[atk_slot].action_total.max(1);
        let in_active_window = matches!(
            act,
            ActionKind::JumpPunch | ActionKind::JumpKick | ActionKind::Shoryuken | ActionKind::Tatsumaki
        ) || (timer <= (total * 3) / 4 && timer >= total / 4);
        if !in_active_window {
            return;
        }

        if self.fighters[def_slot].invuln_timer > 0
            || self.fighters[def_slot].action == ActionKind::KnockedDown
        {
            return;
        }

        let atk_x = self.fighters[atk_slot].x;
        let atk_y = self.fighters[atk_slot].y;
        let def_x = self.fighters[def_slot].x;
        let def_y = self.fighters[def_slot].y;

        let dir = if self.fighters[atk_slot].facing_right {
            1.0
        } else {
            -1.0
        };
        let signed_dx = (def_x - atk_x) * dir;
        if signed_dx < -14.0 || signed_dx > reach {
            return;
        }
        let hit_y = atk_y + hit_y_off;
        let def_top = if self.fighters[def_slot].action == ActionKind::Crouch {
            def_y - 62.0
        } else {
            def_y - 96.0
        };
        if hit_y < def_top - 16.0 || hit_y > def_y + 8.0 {
            return;
        }

        self.fighters[atk_slot].hit_registered = true;
        self.apply_hit(
            atk_slot,
            def_slot,
            def_pad,
            base_dmg,
            is_low,
            knockdown || self.fighters[def_slot].airborne(),
            (atk_x + def_x) * 0.5,
            hit_y,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_hit(
        &mut self,
        atk_slot: usize,
        def_slot: usize,
        def_pad: FighterPad,
        damage: i32,
        is_low: bool,
        knockdown: bool,
        spark_x: f32,
        spark_y: f32,
    ) {
        let holding_back = (self.fighters[def_slot].facing_right && def_pad.left)
            || (!self.fighters[def_slot].facing_right && def_pad.right);
        let can_block = !self.fighters[def_slot].airborne()
            && matches!(
                self.fighters[def_slot].action,
                ActionKind::Idle
                    | ActionKind::WalkBack
                    | ActionKind::WalkFwd
                    | ActionKind::Crouch
                    | ActionKind::BlockStand
                    | ActionKind::BlockCrouch
            );
        let blocked = holding_back && can_block && (!is_low || def_pad.down);

        let push_dir = if self.fighters[atk_slot].x <= self.fighters[def_slot].x {
            1.0
        } else {
            -1.0
        };

        if blocked {
            let chip = if damage >= 30 { 4 } else { 1 };
            self.fighters[def_slot].hp = (self.fighters[def_slot].hp - chip).max(1);
            self.fighters[def_slot].action = if def_pad.down {
                ActionKind::BlockCrouch
            } else {
                ActionKind::BlockStand
            };
            self.fighters[def_slot].action_timer = 12;
            self.fighters[def_slot].action_total = 12;
            self.fighters[def_slot].vx = push_dir * 2.4;
            self.hitstop_frames = 4;
            self.sparks.push(HitSpark {
                x: spark_x,
                y: spark_y,
                large: false,
                timer: 8,
            });
            self.audio.trigger(SoundEvent::Block);
            self.award_score(atk_slot, 100);
        } else {
            // Sagat & late bosses deal slightly higher damage; player specials keep authentic SF1 punch!
            let final_dmg = if self.fighters[atk_slot].char_id == 11 {
                (damage * 5) / 4
            } else {
                damage
            };
            self.fighters[def_slot].hp = (self.fighters[def_slot].hp - final_dmg).max(0);
            self.hitstop_frames = if final_dmg >= 22 { 7 } else { 5 };
            self.sparks.push(HitSpark {
                x: spark_x,
                y: spark_y,
                large: final_dmg >= 20,
                timer: 11,
            });
            self.award_score(atk_slot, (final_dmg as u32) * 50);

            if self.fighters[def_slot].hp <= 0 || knockdown {
                self.fighters[def_slot].action = ActionKind::AirKnockback;
                self.fighters[def_slot].action_timer = 36;
                self.fighters[def_slot].action_total = 36;
                self.fighters[def_slot].vx = push_dir * 3.4;
                self.fighters[def_slot].vy = -5.4;
                self.fighters[def_slot].y -= 2.0;
                self.fighters[def_slot].invuln_timer = 24;
                if self.fighters[def_slot].hp <= 0 {
                    self.audio.trigger(SoundEvent::FighterKo(def_slot == 1));
                } else {
                    self.audio.trigger(SoundEvent::HitHeavy);
                }
            } else {
                self.fighters[def_slot].action = ActionKind::HitStun;
                self.fighters[def_slot].action_timer = 16;
                self.fighters[def_slot].action_total = 16;
                self.fighters[def_slot].vx = push_dir * 2.8;
                self.audio.trigger(if final_dmg >= 20 {
                    SoundEvent::HitHeavy
                } else {
                    SoundEvent::HitLight
                });
            }
        }
    }

    fn update_projectiles(&mut self) {
        for p in &mut self.projectiles {
            if !p.active {
                continue;
            }
            p.x += p.vx;
            p.frame = p.frame.wrapping_add(1);
            if p.x < self.camera_x - 32.0 || p.x > self.camera_x + (SCREEN_WIDTH as f32) + 32.0 {
                p.active = false;
            }
        }

        // Clashing opposing projectiles cancel each other with a large spark!
        let len = self.projectiles.len();
        for i in 0..len {
            for j in (i + 1)..len {
                if self.projectiles[i].active
                    && self.projectiles[j].active
                    && self.projectiles[i].owner != self.projectiles[j].owner
                    && (self.projectiles[i].x - self.projectiles[j].x).abs() < 24.0
                    && (self.projectiles[i].y - self.projectiles[j].y).abs() < 28.0
                {
                    let sx = (self.projectiles[i].x + self.projectiles[j].x) * 0.5;
                    let sy = (self.projectiles[i].y + self.projectiles[j].y) * 0.5;
                    self.projectiles[i].active = false;
                    self.projectiles[j].active = false;
                    self.sparks.push(HitSpark {
                        x: sx,
                        y: sy,
                        large: true,
                        timer: 12,
                    });
                    self.audio.trigger(SoundEvent::Block);
                }
            }
        }

        // Projectile vs Opponent fighter
        let mut hits = Vec::new();
        for (idx, p) in self.projectiles.iter().enumerate() {
            if !p.active {
                continue;
            }
            let def = 1 - p.owner;
            if self.fighters[def].invuln_timer > 0
                || self.fighters[def].action == ActionKind::KnockedDown
            {
                continue;
            }
            let fx = self.fighters[def].x;
            let fy = self.fighters[def].y;
            let top = if self.fighters[def].action == ActionKind::Crouch {
                fy - 58.0
            } else {
                fy - 94.0
            };
            // High Tiger Shot can be ducked under when crouching!
            if p.kind == ProjectileKind::TigerShotHigh
                && self.fighters[def].action == ActionKind::Crouch
            {
                continue;
            }
            if (p.x - fx).abs() < 28.0 && p.y >= top && p.y <= fy {
                hits.push((idx, p.owner, def, p.damage, p.x, p.y));
            }
        }

        for (p_idx, atk, def, dmg, sx, sy) in hits {
            self.projectiles[p_idx].active = false;
            let def_pad = if def == 0 {
                self.prev_inputs.p1
            } else {
                self.prev_inputs.p2
            };
            self.apply_hit(atk, def, def_pad, dmg, false, dmg >= 30, sx, sy);
        }

        self.projectiles.retain(|p| p.active);
    }

    fn award_score(&mut self, slot: usize, pts: u32) {
        if self.fighters[slot].is_cpu {
            return;
        }
        if slot == 0 && self.human_side == 0 {
            self.p1_score = self.p1_score.saturating_add(pts);
        } else {
            self.p2_score = self.p2_score.saturating_add(pts);
        }
    }

    fn finish_round(&mut self) {
        self.mode = GameMode::RoundOver;
        self.mode_timer = 0;
        self.projectiles.clear();

        let hp0 = self.fighters[0].hp;
        let hp1 = self.fighters[1].hp;
        if hp0 >= hp1 {
            self.fighters[0].rounds_won += 1;
            if hp0 > 0 {
                self.fighters[0].action = ActionKind::Victory;
                self.fighters[0].y = FLOOR_Y;
            }
            // Time + vitality bonus for human winner
            let time_bonus = u32::from(self.round_time_bcd) * 100;
            let life_bonus = (hp0.max(0) as u32) * 50;
            self.award_score(0, time_bonus + life_bonus);
            self.audio.trigger(SoundEvent::RoundClearBgm);
            if !self.fighters[0].is_cpu {
                self.audio.trigger(SoundEvent::VoiceYouWin);
            }
        } else {
            self.fighters[1].rounds_won += 1;
            self.fighters[1].action = ActionKind::Victory;
            self.fighters[1].y = FLOOR_Y;
            let time_bonus = u32::from(self.round_time_bcd) * 100;
            let life_bonus = (hp1.max(0) as u32) * 50;
            self.award_score(1, time_bonus + life_bonus);
            if !self.fighters[1].is_cpu {
                self.audio.trigger(SoundEvent::RoundClearBgm);
                self.audio.trigger(SoundEvent::VoiceYouWin);
            } else {
                self.audio.trigger(SoundEvent::VoiceYouLose);
            }
        }
    }

    fn step_round_over(&mut self) {
        self.fighters[0].anim_tick = self.fighters[0].anim_tick.wrapping_add(1);
        self.fighters[1].anim_tick = self.fighters[1].anim_tick.wrapping_add(1);
        self.integrate_fighter_physics(0);
        self.integrate_fighter_physics(1);

        if self.mode_timer < 150 {
            return;
        }

        let w0 = self.fighters[0].rounds_won >= 2;
        let w1 = self.fighters[1].rounds_won >= 2;
        if !w0 && !w1 {
            self.round_number = self.round_number.saturating_add(1).min(5);
            self.begin_round();
            return;
        }

        if self.versus_2p {
            // 2-Player Versus match concluded: winner stays on for 1P campaign or rematch!
            let winner_side = if w0 { 0 } else { 1 };
            self.versus_2p = false;
            self.human_side = winner_side;
            self.setup_campaign_stage();
            return;
        }

        if w0 {
            // Human won the 1P campaign stage!
            self.stage_progress += 1;
            if self.stage_progress >= 10 {
                // Defeated Sagat! World Warrior Ending!
                self.mode = GameMode::VictoryEnding;
                self.mode_timer = 0;
                self.award_score(0, 50_000);
                self.audio.trigger(SoundEvent::EndingBgm);
            } else if self.stage_progress % 2 == 0 && self.stage_progress <= 8 {
                // Country cleared -> Enter Brick/Board Breaking Bonus Stage!
                self.mode = GameMode::BonusStage;
                self.mode_timer = 0;
                self.bonus_meter = 0.0;
                self.bonus_meter_rising = true;
                self.bonus_locked = false;
                self.bonus_broken_level = 0;
                self.audio.trigger(SoundEvent::BonusBgm);
            } else {
                self.setup_campaign_stage();
            }
        } else {
            // CPU defeated human -> 10-second Arcade Continue countdown!
            self.mode = GameMode::ContinuePrompt;
            self.mode_timer = 0;
            self.audio.trigger(SoundEvent::ContinueBgm);
        }
    }

    fn step_bonus_stage(&mut self, inputs: GameInputs, prev: GameInputs) {
        let pad = if self.human_side == 0 { inputs.p1 } else { inputs.p2 };
        let ppad = if self.human_side == 0 { prev.p1 } else { prev.p2 };

        if !self.bonus_locked {
            if self.bonus_meter_rising {
                self.bonus_meter += 0.036;
                if self.bonus_meter >= 1.0 {
                    self.bonus_meter = 1.0;
                    self.bonus_meter_rising = false;
                }
            } else {
                self.bonus_meter -= 0.036;
                if self.bonus_meter <= 0.0 {
                    self.bonus_meter = 0.0;
                    self.bonus_meter_rising = true;
                }
            }

            if self.edge_any_attack(pad, ppad) || self.mode_timer >= 360 {
                self.bonus_locked = true;
                self.mode_timer = 0;
                self.bonus_broken_level = if self.bonus_meter >= 0.86 {
                    3
                } else if self.bonus_meter >= 0.58 {
                    2
                } else if self.bonus_meter >= 0.28 {
                    1
                } else {
                    0
                };
                let pts = (self.bonus_broken_level as u32 + 1) * 3_000;
                self.award_score(0, pts);
                self.audio.trigger(SoundEvent::BonusBreak);
            }
        } else if self.mode_timer >= 135 {
            self.setup_campaign_stage();
        }
    }

    fn enter_game_over_or_name_entry(&mut self) {
        let best_human_score = self.p1_score.max(self.p2_score);
        if best_human_score > self.leaderboard[4].score {
            self.mode = GameMode::NameEntry;
            self.mode_timer = 0;
            self.name_entry_initials = ['A', 'A', 'A'];
            self.name_entry_pos = 0;
            self.audio.trigger(SoundEvent::NameEntryBgm);
        } else {
            self.mode = GameMode::GameOver;
            self.mode_timer = 0;
            self.audio.trigger(SoundEvent::GameOverBgm);
        }
    }

    fn step_name_entry(&mut self, inputs: GameInputs, prev: GameInputs) {
        let pad = if self.p2_score > self.p1_score {
            inputs.p2
        } else {
            inputs.p1
        };
        let ppad = if self.p2_score > self.p1_score {
            prev.p2
        } else {
            prev.p1
        };

        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789. ";
        let cur_ch = self.name_entry_initials[self.name_entry_pos];
        let mut idx = ALPHABET
            .iter()
            .position(|&c| c as char == cur_ch)
            .unwrap_or(0);

        if (pad.right && !ppad.right) || (pad.up && !ppad.up) {
            idx = (idx + 1) % ALPHABET.len();
            self.name_entry_initials[self.name_entry_pos] = ALPHABET[idx] as char;
            self.audio.trigger(SoundEvent::CursorMove);
        } else if (pad.left && !ppad.left) || (pad.down && !ppad.down) {
            idx = (idx + ALPHABET.len() - 1) % ALPHABET.len();
            self.name_entry_initials[self.name_entry_pos] = ALPHABET[idx] as char;
            self.audio.trigger(SoundEvent::CursorMove);
        }

        if self.edge_any_attack(pad, ppad)
            || (inputs.start1 && !prev.start1)
            || (inputs.start2 && !prev.start2)
        {
            self.audio.trigger(SoundEvent::Confirm);
            self.name_entry_pos += 1;
            if self.name_entry_pos >= 3 {
                self.commit_leaderboard_entry();
            }
        } else if self.mode_timer >= 900 {
            self.commit_leaderboard_entry();
        }
    }

    fn commit_leaderboard_entry(&mut self) {
        let score = self.p1_score.max(self.p2_score);
        let entry = HighScoreEntry {
            initials: self.name_entry_initials,
            score,
        };
        for i in 0..5 {
            if score > self.leaderboard[i].score {
                for j in (i + 1..5).rev() {
                    self.leaderboard[j] = self.leaderboard[j - 1].clone();
                }
                self.leaderboard[i] = entry;
                break;
            }
        }
        self.high_score = self.leaderboard[0].score;
        self.mode = GameMode::GameOver;
        self.mode_timer = 0;
        self.audio.trigger(SoundEvent::GameOverBgm);
    }

    // =========================================================================
    // 4-Layer Hardware Renderer (BG 16x16 -> FG 16x16 -> Sprites 16x16 -> TX 8x8)
    // =========================================================================

    pub fn render(&mut self) {
        self.tx_vram.fill(0x103c); // Pen 3 transparent space tile

        match self.mode {
            GameMode::Attract => self.render_attract(),
            GameMode::CountrySelect => self.render_country_select(),
            GameMode::VsIntro => self.render_vs_intro(),
            GameMode::RoundIntro | GameMode::Fighting | GameMode::RoundOver => {
                self.render_arena();
            }
            GameMode::BonusStage => self.render_bonus_stage(),
            GameMode::ContinuePrompt => self.render_continue_screen(),
            GameMode::VictoryEnding => self.render_ending_screen(),
            GameMode::NameEntry => self.render_name_entry(),
            GameMode::GameOver => self.render_game_over(),
        }
    }

    fn tx_put_str(&mut self, row: usize, col_vis: usize, text: &str, pal: u8) {
        // Visible area starts at TX column 8 (x = 64..447) and TX row 2 (y = 16..239)
        let hw_row = row + 2;
        if hw_row >= 32 {
            return;
        }
        for (i, ch) in text.chars().enumerate() {
            let hw_col = col_vis + 8 + i;
            if hw_col < 56 {
                let code = char_to_tx_tile(ch) & 0x3ff;
                self.tx_vram[hw_row * 64 + hw_col] = (u16::from(pal & 0x0f) << 12) | code;
            }
        }
    }

    fn render_attract(&mut self) {
        let (bg_pals, fg_pals) = title_palettes();

        match self.attract_phase {
            0 => {
                // Phase 0: Authentic 7-frame Animated Brick Wall Punch-Through Intro!
                let (bg_sc, fg_sc, show_logo) = if self.mode_timer < 32 {
                    (0x0600, 0x0000, false) // Intact brick wall
                } else if self.mode_timer < 56 {
                    (0x0600, 0x0180, false) // Crack appears
                } else if self.mode_timer < 72 {
                    (0x0000, 0x0300, false) // Wall bulges as Joe punches
                } else if self.mode_timer < 88 {
                    (0x0000, 0x0480, false) // Bricks shatter open
                } else if self.mode_timer < 104 {
                    (0x0180, 0x0600, false) // Bricks tumble down
                } else if self.mode_timer < 122 {
                    (0x0300, 0x0780, false) // Joe turns
                } else if self.mode_timer < 155 {
                    (0x0480, 0x0900, false) // Joe turns away inside hole
                } else {
                    (0x0480, 0x0900, true) // STREET FIGHTER logo bursts out!
                };

                self.draw_tilemap_layers(bg_sc, fg_sc, bg_pals, fg_pals, true, true);
                if show_logo {
                    stamp_title_logo(&mut self.tx_vram);
                }

                if self.free_play {
                    self.tx_put_str(24, 19, "FREE PLAY", 6);
                } else {
                    self.tx_put_str(24, 18, &format!("CREDIT  {:02}", self.credits), 6);
                }

                // Clean game title replacing year, company name, and copyright notice
                self.tx_put_str(26, 17, "STREET FIGHTER", 4);
            }
            1 => {
                // Phase 1: Iconic Black Title Screen with STREET FIGHTER logo
                self.clear_fb([0, 0, 0]);
                stamp_title_logo(&mut self.tx_vram);

                if ((self.mode_timer / 24) & 1) == 0 {
                    if self.can_spend_credit(1) {
                        self.tx_put_str(20, 15, "PUSH START BUTTON", 0);
                    } else {
                        self.tx_put_str(20, 18, "INSERT COIN", 1);
                    }
                }
                if self.free_play {
                    self.tx_put_str(23, 19, "FREE PLAY", 6);
                } else {
                    self.tx_put_str(23, 18, &format!("CREDIT  {:02}", self.credits), 6);
                }
                self.tx_put_str(26, 17, "STREET FIGHTER", 4);
            }
            2 => {
                // Phase 2: Authentic 2-column RANKING BEST 10 over World Map
                self.draw_tilemap_layers(0x0c00, 0x1980, bg_pals, fg_pals, false, true);
                self.draw_dim_box(22, 18, 340, 178);
                self.tx_put_str(3, 16, "RANKING BEST 10", 6);

                let extra_ranks: [(&str, u32); 5] = [
                    ("WAK", 42_000),
                    ("KTU", 36_000),
                    ("TOR", 30_000),
                    ("EAE", 24_000),
                    ("KEI", 18_000),
                ];
                for i in 0..5 {
                    let ini: String = self.leaderboard[i].initials.iter().collect();
                    let sc = self.leaderboard[i].score;
                    let pal = if i == 0 { 4 } else { 0 };
                    self.tx_put_str(
                        6 + i * 3,
                        4,
                        &format!("{}. {:07} {}", i + 1, sc, ini),
                        pal,
                    );
                    let (e_ini, e_sc) = extra_ranks[i];
                    self.tx_put_str(
                        6 + i * 3,
                        25,
                        &format!("{:2}. {:07} {}", i + 6, e_sc, e_ini),
                        0,
                    );
                }
                if self.free_play {
                    self.tx_put_str(23, 19, "FREE PLAY", 6);
                } else {
                    self.tx_put_str(23, 18, &format!("CREDIT  {:02}", self.credits), 6);
                }
                self.tx_put_str(26, 17, "STREET FIGHTER", 4);
            }
            _ => {
                // Phase 3: Live AI vs AI Demo Fight in an authentic arena!
                self.render_arena();
                if self.mode_timer <= 35 {
                    self.tx_put_str(11, 21, "FIGHT!", 1);
                }
                if ((self.mode_timer / 24) & 1) == 0 {
                    let prompt = if self.free_play {
                        "FREE PLAY  -  PUSH START"
                    } else {
                        "INSERT COIN"
                    };
                    self.tx_put_str(26, 12, prompt, 6);
                }
                self.draw_tx_layer();
                return;
            }
        }

        self.draw_tx_layer();
    }

    fn render_country_select(&mut self) {
        // Authentic 4-Country Flag Selection Screen (`fg_scroll = 0x4380`, `PAL_FG_COUNTRIES[1]`)
        let (bg_pals, _) = title_palettes();
        let (_, fg_pals) = stage_palettes(1);
        self.draw_tilemap_layers(0x0000, 0x4380, bg_pals, fg_pals, false, true);

        self.tx_put_str(2, 13, "SELECT START COUNTRY", 6);
        // Flag coordinates on the 384x224 screen:
        // Top-Left: Japan (x=80..176, y=48..104) | Top-Right: USA (x=208..304, y=48..104)
        // Bot-Left: England (x=80..176, y=128..184) | Bot-Right: China (x=208..304, y=128..184)
        let boxes = [
            (78, 46, 100, 60, "JAPAN", 13, 13),
            (206, 46, 100, 60, "U.S.A.", 29, 13),
            (78, 126, 100, 60, "ENGLAND", 12, 23),
            (206, 126, 100, 60, "CHINA", 30, 23),
        ];
        for (idx, &(bx, by, bw, bh, label, tx_c, tx_r)) in boxes.iter().enumerate() {
            let selected = (self.selected_country & 3) == idx;
            let pal = if selected { 6 } else { 10 };
            self.tx_put_str(tx_r, tx_c, label, pal);
            if selected {
                let pulse = if ((self.mode_timer / 6) & 1) == 0 {
                    [255, 230, 40]
                } else {
                    [255, 90, 30]
                };
                self.draw_rect_outline(bx, by, bw, bh, pulse);
                self.draw_rect_outline(bx - 1, by - 1, bw + 2, bh + 2, pulse);
            }
        }
        let secs = ((420u32.saturating_sub(self.mode_timer)) / 60).min(9);
        self.tx_put_str(26, 16, &format!("TIME  0{}  PRESS PUNCH", secs), 0);
        self.draw_tx_layer();
    }

    fn render_vs_intro(&mut self) {
        // Authentic Tiger-Archway VS Screen (`fg_scroll = 0x4080`) behind unobstructed fighter portraits!
        self.clear_fb([8, 10, 18]);
        let (_, fg_arch_pals) = stage_palettes(4);
        let (bg_title_pals, _) = title_palettes();

        // Draw golden Tiger Archway (`fg_scroll = 0x4080`) FIRST so portraits are always in front
        self.draw_tilemap_layers(0x0000, 0x4080, bg_title_pals, fg_arch_pals, false, true);

        // Draw left portrait (Fighter 0) and right portrait (Fighter 1) centered cleanly in front of the archway
        let f0 = &FIGHTER_SPRITES[self.fighters[0].char_id];
        let f1 = &FIGHTER_SPRITES[self.fighters[1].char_id];
        let (p0_bg_pals, _) = stage_palettes(f0.portrait_pal_bank);
        let (p1_bg_pals, _) = stage_palettes(f1.portrait_pal_bank);

        self.blit_bg_portrait(f0.portrait_bg_scroll, p0_bg_pals, 102, 76, false);
        self.blit_bg_portrait(f1.portrait_bg_scroll, p1_bg_pals, 194, 76, true);

        if self.versus_2p {
            self.tx_put_str(4, 19, "2P VERSUS", 6);
        } else {
            self.tx_put_str(4, 20, &format!("STAGE {:02}", self.stage_progress + 1), 6);
        }

        self.tx_put_str(22, 10, f0.name, 4);
        self.tx_put_str(22, 22, "VS", 1);
        self.tx_put_str(22, 31, f1.name, 4);
        self.draw_tx_layer();
    }

    fn blit_bg_portrait(
        &mut self,
        portrait_scroll: u16,
        bg_pals: &[[[u8; 3]; 16]; 16],
        dest_x: i32,
        dest_y: i32,
        flip_x: bool,
    ) {
        // In the arcade BG tilemap, each character portrait sits in an ~80x80 window around
        // screen x = 144..224, y = 40..128 when bg_scroll = portrait_scroll.
        let src_x0 = 140usize;
        let src_y0 = 32usize;
        let pw = 88usize;
        let ph = 92usize;
        for py in 0..ph {
            let ty_world = src_y0 + py + 16;
            let row = (ty_world >> 4) & 15;
            let py_in_tile = ty_world & 15;
            let sy = dest_y + (py as i32);
            if !(0..SCREEN_HEIGHT as i32).contains(&sy) {
                continue;
            }
            for px in 0..pw {
                let wx = (src_x0 + px + 64 + usize::from(portrait_scroll)) & 0x7fff;
                let col = wx >> 4;
                let px_in_tile = wx & 15;
                let (code, color, attr) = self.gfx.bg_cell(col, row);
                let tx = if (attr & 1) != 0 {
                    15 - px_in_tile
                } else {
                    px_in_tile
                };
                let ty = if (attr & 2) != 0 {
                    15 - py_in_tile
                } else {
                    py_in_tile
                };
                let pen = self.gfx.bg_tiles[usize::from(code) * 256 + ty * 16 + tx];
                if pen == 0 || pen == 15 {
                    continue;
                }
                let out_px = if flip_x { pw - 1 - px } else { px };
                let sx = dest_x + (out_px as i32);
                if (0..SCREEN_WIDTH as i32).contains(&sx) {
                    let rgb = bg_pals[usize::from(color)][usize::from(pen)];
                    self.put_px(sx as usize, sy as usize, rgb);
                }
            }
        }
    }

    fn render_arena(&mut self) {
        let stg = &STAGES[self.current_stage_idx];
        let (bg_pals, fg_pals) = stage_palettes(stg.country_idx);

        // Parallax BG (0.65x camera offset) + 1.0x FG camera offset (`0..240`, center = 120 = 0x0078..0x00c0)
        let fg_cam = (self.camera_x.round() as i32).clamp(0, 240) as u16;
        let bg_cam = ((self.camera_x * 0.75).round() as i32 + 30).clamp(0, 240) as u16;
        let bg_scroll = stg.bg_base_scroll.wrapping_add(bg_cam);
        let fg_scroll = stg.fg_base_scroll.wrapping_add(fg_cam);

        self.draw_tilemap_layers(bg_scroll, fg_scroll, bg_pals, fg_pals, true, true);

        // Fighter drop shadows on the ground
        for i in 0..2 {
            let sx = (self.fighters[i].x - self.camera_x).round() as i32;
            self.draw_shadow(sx, FLOOR_Y as i32);
        }

        // Draw fighters (attacker on top!)
        let first = if matches!(
            self.fighters[0].action,
            ActionKind::HitStun | ActionKind::AirKnockback | ActionKind::KnockedDown
        ) {
            0
        } else {
            1
        };
        self.draw_fighter(first);
        self.draw_fighter(1 - first);

        // Draw projectiles
        for i in 0..self.projectiles.len() {
            if !self.projectiles[i].active {
                continue;
            }
            let sx = (self.projectiles[i].x - self.camera_x).round() as i32;
            let sy = self.projectiles[i].y.round() as i32;
            let flip_x = self.projectiles[i].vx < 0.0;
            let frame = self.projectiles[i].frame;
            let pal = self.projectiles[i].palette;
            let rect = match self.projectiles[i].kind {
                ProjectileKind::Hadouken => {
                    if (frame & 2) == 0 {
                        SPR_HADOUKEN_BALL
                    } else {
                        SPR_HADOUKEN_TRAIL
                    }
                }
                ProjectileKind::Shuriken => {
                    if (frame & 2) == 0 {
                        SPR_SHURIKEN_A
                    } else {
                        SPR_SHURIKEN_B
                    }
                }
                ProjectileKind::TigerShotHigh => SPR_TIGER_SHOT_HI,
                ProjectileKind::TigerShotLow => SPR_TIGER_SHOT_LO,
            };
            self.draw_sprite_rect(rect, pal, sx, sy + 16, flip_x);
        }

        // Draw hit sparks
        for i in 0..self.sparks.len() {
            let sx = (self.sparks[i].x - self.camera_x).round() as i32;
            let sy = self.sparks[i].y.round() as i32;
            let rect = if self.sparks[i].large {
                SPR_HIT_SPARK_LG
            } else {
                SPR_HIT_SPARK_SM
            };
            self.draw_sprite_rect(rect, 0, sx, sy + 16, false);
        }

        // Draw arcade HUD (scores, vitality bars, timer, round stars, fighter names)
        self.draw_fight_hud();

        // Round intro / KO / Winner callout banners
        match self.mode {
            GameMode::RoundIntro => {
                if self.mode_timer < 62 {
                    self.tx_put_str(11, 20, &format!("ROUND  {}", self.round_number), 6);
                } else {
                    self.tx_put_str(11, 21, "FIGHT!", 1);
                }
            }
            GameMode::RoundOver => {
                if self.round_time_bcd == 0 && self.fighters[0].hp > 0 && self.fighters[1].hp > 0 {
                    self.tx_put_str(10, 19, "TIME OVER!", 1);
                }
                let winner = if self.fighters[0].hp >= self.fighters[1].hp {
                    FIGHTER_SPRITES[self.fighters[0].char_id].name
                } else {
                    FIGHTER_SPRITES[self.fighters[1].char_id].name
                };
                self.tx_put_str(12, 17, &format!("{}  WINS!", winner), 6);
            }
            _ => {}
        }

        self.draw_tx_layer();
    }

    fn draw_fight_hud(&mut self) {
        let f0_name = FIGHTER_SPRITES[self.fighters[0].char_id].name;
        let f1_name = FIGHTER_SPRITES[self.fighters[1].char_id].name;

        self.tx_put_str(
            0,
            1,
            &format!(
                "1P {:07}      HI {:07}      2P {:07}",
                self.p1_score, self.high_score, self.p2_score
            ),
            0,
        );

        // Vitality gauge bars (left fighter: x=24..168, right fighter: x=216..360, y=22..31)
        let w0 = ((self.fighters[0].hp.clamp(0, MAX_HP) as usize) * 144) / (MAX_HP as usize);
        let w1 = ((self.fighters[1].hp.clamp(0, MAX_HP) as usize) * 144) / (MAX_HP as usize);

        self.draw_filled_rect(23, 21, 146, 10, [220, 220, 240]);
        self.draw_filled_rect(24, 22, 144, 8, [150, 16, 16]);
        if w0 > 0 {
            // Left bar drains toward center (right-aligned toward KO badge)
            self.draw_filled_rect(24 + (144 - w0), 22, w0, 8, [250, 220, 24]);
        }

        self.draw_filled_rect(215, 21, 146, 10, [220, 220, 240]);
        self.draw_filled_rect(216, 22, 144, 8, [150, 16, 16]);
        if w1 > 0 {
            self.draw_filled_rect(216, 22, w1, 8, [250, 220, 24]);
        }

        // Center KO & Timer box
        self.tx_put_str(1, 23, "KO", 1);
        self.tx_put_str(2, 23, &format!("{:02}", self.round_time_bcd), 6);

        // Names & Round Win indicators
        let stars0 = "*".repeat(usize::from(self.fighters[0].rounds_won));
        let stars1 = "*".repeat(usize::from(self.fighters[1].rounds_won));
        self.tx_put_str(3, 2, &format!("{} {}", f0_name, stars0), 4);
        let right_label = format!("{} {}", stars1, f1_name);
        let right_col = 45usize.saturating_sub(right_label.len());
        self.tx_put_str(3, right_col, &right_label, 4);

        // Authentic bottom-left yellow TIME readout (matching original arcade HUD)
        self.tx_put_str(26, 2, &format!("TIME {:02}", self.round_time_bcd), 6);

        if !self.versus_2p && self.mode != GameMode::Attract {
            let join_col = if self.human_side == 0 { 33 } else { 14 };
            if ((self.frame_count / 30) & 1) == 0 {
                self.tx_put_str(26, join_col, "PUSH START", 0);
            }
        }
    }

    fn render_bonus_stage(&mut self) {
        // Authentic Bonus Stage Tile-Breaking Dojo (`bg_scroll = 0x1380, fg_scroll = 0x1680`)
        let (bg_pals, fg_pals) = title_palettes();
        self.draw_tilemap_layers(0x1380, 0x1680, bg_pals, fg_pals, true, true);

        // Stack of roofing tiles on table + Ryu/Ken striking!
        let stack_sprite = SPR_BONUS_TILES_STACK[self.bonus_broken_level.min(3)];
        self.draw_sprite_rect(stack_sprite, 11, 192, 188, false);

        let hero_id = if self.human_side == 0 { 0 } else { 1 };
        let hero_sp = &FIGHTER_SPRITES[hero_id];
        let pose = if self.bonus_locked {
            hero_sp.punch_heavy
        } else {
            hero_sp.idle[((self.mode_timer / 10) as usize) % 3]
        };
        self.draw_sprite_rect(pose, hero_sp.palette, 138, 204, true);

        // Power Gauge Bar
        self.tx_put_str(2, 14, "BONUS STAGE  BREAK TILES!", 6);
        self.draw_filled_rect(111, 43, 162, 12, [240, 240, 255]);
        self.draw_filled_rect(112, 44, 160, 10, [30, 34, 52]);
        let fill = ((self.bonus_meter.clamp(0.0, 1.0) * 160.0) as usize).min(160);
        if fill > 0 {
            let col = if self.bonus_meter > 0.82 {
                [255, 70, 30]
            } else {
                [60, 225, 110]
            };
            self.draw_filled_rect(112, 44, fill, 10, col);
        }

        if !self.bonus_locked {
            self.tx_put_str(6, 13, "TIMING: PRESS PUNCH AT MAX!", 0);
        } else {
            let broken = (self.bonus_broken_level + 1) * 3;
            self.tx_put_str(
                6,
                14,
                &format!("BROKEN {:02}   BONUS {:05}!", broken, broken * 1000),
                4,
            );
        }

        self.draw_tx_layer();
    }

    fn render_continue_screen(&mut self) {
        // Authentic Continue / Crowd Arena (`bg_scroll = 0x0c00, fg_scroll = 0x0d80`)
        let (bg_pals, fg_pals) = title_palettes();
        self.draw_tilemap_layers(0x0c00, 0x0d80, bg_pals, fg_pals, true, true);
        self.draw_dim_box(84, 62, 216, 104);

        let count = (9u32).saturating_sub(self.mode_timer / 60);
        self.tx_put_str(8, 18, "CONTINUE ?", 6);
        self.tx_put_str(12, 22, &format!("0{}", count), 1);
        self.tx_put_str(16, 15, "PUSH START BUTTON", 0);
        if self.free_play {
            self.tx_put_str(19, 19, "FREE PLAY", 4);
        } else {
            self.tx_put_str(19, 18, &format!("CREDIT  {:02}", self.credits), 4);
        }
        self.draw_tx_layer();
    }

    fn render_ending_screen(&mut self) {
        // Authentic Ryu/Crowd Victory Screen (`bg_scroll = 0x0c00, fg_scroll = 0x0f00`)
        let (bg_pals, fg_pals) = title_palettes();
        let fg_anim = if ((self.mode_timer / 24) & 1) == 0 {
            0x0d80
        } else {
            0x0f00
        };
        self.draw_tilemap_layers(0x0c00, fg_anim, bg_pals, fg_pals, true, true);
        self.draw_dim_box(44, 18, 296, 56);
        self.tx_put_str(2, 11, "CONGRATULATIONS!", 6);
        self.tx_put_str(4, 7, "YOU ARE THE NEW WORLD WARRIOR", 4);
        self.tx_put_str(6, 14, "MASTER OF STREET FIGHTER", 0);
        self.draw_tx_layer();
    }

    fn render_name_entry(&mut self) {
        let (bg_pals, fg_pals) = title_palettes();
        self.draw_tilemap_layers(0x0c00, 0x1980, bg_pals, fg_pals, false, true);
        self.draw_dim_box(52, 36, 280, 148);

        let score = self.p1_score.max(self.p2_score);
        self.tx_put_str(5, 13, "ENTER YOUR INITIALS", 6);
        self.tx_put_str(8, 16, &format!("SCORE  {:08}", score), 4);

        for i in 0..3 {
            let ch = self.name_entry_initials[i];
            let pal = if i == self.name_entry_pos && ((self.mode_timer / 8) & 1) == 0 {
                1
            } else {
                6
            };
            self.tx_put_str(13, 20 + i * 3, &ch.to_string(), pal);
            if i == self.name_entry_pos {
                self.tx_put_str(14, 20 + i * 3, "-", 1);
            }
        }
        self.tx_put_str(18, 10, "JOYSTICK: LETTER   PUNCH: OK", 0);
        self.draw_tx_layer();
    }

    fn render_game_over(&mut self) {
        // Authentic `GAME OVER` Crowd Screen (`bg_scroll = 0x0c00, fg_scroll = 0x0c00`)
        let (bg_pals, fg_pals) = title_palettes();
        self.draw_tilemap_layers(0x0c00, 0x0c00, bg_pals, fg_pals, true, true);
        self.tx_put_str(25, 17, "STREET FIGHTER", 4);
        self.draw_tx_layer();
    }

    fn draw_fighter(&mut self, slot: usize) {
        let f = &self.fighters[slot];
        if f.invuln_timer > 0 && (f.invuln_timer & 2) != 0 && f.hp > 0 {
            return;
        }
        let sp = &FIGHTER_SPRITES[f.char_id % FIGHTER_SPRITES.len()];
        let rect = f.current_pose();
        let sx = (f.x - self.camera_x).round() as i32;
        let sy = f.y.round() as i32;
        let flip_x = !f.facing_right;
        self.draw_sprite_rect(rect, sp.palette, sx, sy, flip_x);
    }

    /// Renders a rectangular `(cols x rows)` metasprite anchored at bottom-center `(cx, bottom_y)`.
    fn draw_sprite_rect(
        &mut self,
        rect: SpriteRect,
        palette: u8,
        cx: i32,
        bottom_y: i32,
        flip_x: bool,
    ) {
        let pals = sprite_palettes();
        let pal = &pals[usize::from(palette & 0x0f)];
        let w_px = i32::from(rect.cols) * 16;
        let h_px = i32::from(rect.rows) * 16;
        let ox = if flip_x {
            -i32::from(rect.ox)
        } else {
            i32::from(rect.ox)
        };
        let x0 = cx - (w_px / 2) + ox;
        let y0 = bottom_y - h_px + i32::from(rect.oy);

        for r in 0..usize::from(rect.rows) {
            for c in 0..usize::from(rect.cols) {
                let tile_code = usize::from(rect.base_tile) + r * 16 + c;
                if tile_code >= crate::sf1_ref::assets::SPR_TILE_COUNT {
                    continue;
                }
                let draw_col = if flip_x {
                    usize::from(rect.cols) - 1 - c
                } else {
                    c
                };
                let tile_x = x0 + (draw_col as i32) * 16;
                let tile_y = y0 + (r as i32) * 16;
                if tile_x + 16 <= 0
                    || tile_x >= SCREEN_WIDTH as i32
                    || tile_y + 16 <= 0
                    || tile_y >= SCREEN_HEIGHT as i32
                {
                    continue;
                }
                let tile_off = tile_code * 256;
                for py in 0..16usize {
                    let sy = tile_y + (py as i32);
                    if !(0..SCREEN_HEIGHT as i32).contains(&sy) {
                        continue;
                    }
                    for px in 0..16usize {
                        let pen = self.gfx.spr_tiles[tile_off + py * 16 + px];
                        if pen == 15 {
                            continue;
                        }
                        let dx = if flip_x { 15 - px } else { px };
                        let sx = tile_x + (dx as i32);
                        if (0..SCREEN_WIDTH as i32).contains(&sx) {
                            self.put_px(sx as usize, sy as usize, pal[usize::from(pen)]);
                        }
                    }
                }
            }
        }
    }

    fn draw_tilemap_layers(
        &mut self,
        bg_scroll: u16,
        fg_scroll: u16,
        bg_pals: &[[[u8; 3]; 16]; 16],
        fg_pals: &[[[u8; 3]; 16]; 16],
        enable_bg: bool,
        enable_fg: bool,
    ) {
        if !enable_bg && enable_fg {
            // Only clear when caller isn't layering FG over an existing custom background
            if self.mode != GameMode::VsIntro {
                self.clear_fb([0, 0, 0]);
            }
        }

        let bgs = usize::from(bg_scroll);
        let fgs = usize::from(fg_scroll);

        for sy in 0..SCREEN_HEIGHT {
            let ty_world = sy + 16;
            let row = (ty_world >> 4) & 15;
            let py_in_tile = ty_world & 15;

            for sx in 0..SCREEN_WIDTH {
                if enable_bg {
                    let wx = (sx + 64 + bgs) & 0x7fff;
                    let col = wx >> 4;
                    let px_in_tile = wx & 15;
                    let (code, color, attr) = self.gfx.bg_cell(col, row);
                    let tx = if (attr & 1) != 0 {
                        15 - px_in_tile
                    } else {
                        px_in_tile
                    };
                    let ty = if (attr & 2) != 0 {
                        15 - py_in_tile
                    } else {
                        py_in_tile
                    };
                    let pen = self.gfx.bg_tiles[usize::from(code) * 256 + ty * 16 + tx];
                    let rgb = bg_pals[usize::from(color)][usize::from(pen)];
                    self.put_px(sx, sy, rgb);
                }

                if enable_fg {
                    let wx = (sx + 64 + fgs) & 0x7fff;
                    let col = wx >> 4;
                    let px_in_tile = wx & 15;
                    let (code, color, attr) = self.gfx.fg_cell(col, row);
                    let tx = if (attr & 1) != 0 {
                        15 - px_in_tile
                    } else {
                        px_in_tile
                    };
                    let ty = if (attr & 2) != 0 {
                        15 - py_in_tile
                    } else {
                        py_in_tile
                    };
                    let pen = self.gfx.fg_tiles[usize::from(code) * 256 + ty * 16 + tx];
                    if pen != 15 {
                        let rgb = fg_pals[usize::from(color)][usize::from(pen)];
                        self.put_px(sx, sy, rgb);
                    }
                }
            }
        }
    }

    fn draw_tx_layer(&mut self) {
        let pals = tx_palettes();
        for tr in 2..30usize {
            let sy_base = (tr - 2) * 8;
            for tc in 8..56usize {
                let word = self.tx_vram[tr * 64 + tc];
                let code = usize::from(word & 0x3ff);
                if code == 0x3c {
                    continue;
                }
                let flip_x = (word & 0x0400) != 0;
                let flip_y = (word & 0x0800) != 0;
                let pal = &pals[usize::from((word >> 12) & 0x0f)];
                let sx_base = (tc - 8) * 8;
                let tile_off = code * 64;

                for py in 0..8usize {
                    let ty = if flip_y { 7 - py } else { py };
                    for px in 0..8usize {
                        let tx = if flip_x { 7 - px } else { px };
                        let pen = self.gfx.tx_tiles[tile_off + ty * 8 + tx];
                        if pen != 3 {
                            self.put_px(sx_base + px, sy_base + py, pal[usize::from(pen)]);
                        }
                    }
                }
            }
        }
    }

    #[inline]
    fn put_px(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
        let off = (y * SCREEN_WIDTH + x) * 4;
        self.framebuffer[off] = rgb[0];
        self.framebuffer[off + 1] = rgb[1];
        self.framebuffer[off + 2] = rgb[2];
        self.framebuffer[off + 3] = 255;
    }

    fn clear_fb(&mut self, rgb: [u8; 3]) {
        for px in self.framebuffer.chunks_exact_mut(4) {
            px[0] = rgb[0];
            px[1] = rgb[1];
            px[2] = rgb[2];
            px[3] = 255;
        }
    }

    fn draw_filled_rect(&mut self, x: usize, y: usize, w: usize, h: usize, rgb: [u8; 3]) {
        let x1 = (x + w).min(SCREEN_WIDTH);
        let y1 = (y + h).min(SCREEN_HEIGHT);
        for yy in y..y1 {
            for xx in x..x1 {
                self.put_px(xx, yy, rgb);
            }
        }
    }

    fn draw_rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: [u8; 3]) {
        for xx in x..(x + w) {
            if (0..SCREEN_WIDTH as i32).contains(&xx) {
                if (0..SCREEN_HEIGHT as i32).contains(&y) {
                    self.put_px(xx as usize, y as usize, rgb);
                }
                let by = y + h - 1;
                if (0..SCREEN_HEIGHT as i32).contains(&by) {
                    self.put_px(xx as usize, by as usize, rgb);
                }
            }
        }
        for yy in y..(y + h) {
            if (0..SCREEN_HEIGHT as i32).contains(&yy) {
                if (0..SCREEN_WIDTH as i32).contains(&x) {
                    self.put_px(x as usize, yy as usize, rgb);
                }
                let rx = x + w - 1;
                if (0..SCREEN_WIDTH as i32).contains(&rx) {
                    self.put_px(rx as usize, yy as usize, rgb);
                }
            }
        }
    }

    fn draw_dim_box(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let x1 = (x + w).min(SCREEN_WIDTH);
        let y1 = (y + h).min(SCREEN_HEIGHT);
        for yy in y..y1 {
            for xx in x..x1 {
                let off = (yy * SCREEN_WIDTH + xx) * 4;
                self.framebuffer[off] >>= 2;
                self.framebuffer[off + 1] >>= 2;
                self.framebuffer[off + 2] >>= 2;
            }
        }
        self.draw_rect_outline(x as i32, y as i32, w as i32, h as i32, [90, 125, 200]);
    }

    fn draw_shadow(&mut self, cx: i32, floor_y: i32) {
        for dy in -3..=2i32 {
            let sy = floor_y + dy;
            if !(0..SCREEN_HEIGHT as i32).contains(&sy) {
                continue;
            }
            let half_w = 20 - dy.abs() * 3;
            for dx in -half_w..=half_w {
                let sx = cx + dx;
                if (0..SCREEN_WIDTH as i32).contains(&sx) {
                    let off = (sy as usize * SCREEN_WIDTH + sx as usize) * 4;
                    self.framebuffer[off] >>= 1;
                    self.framebuffer[off + 1] >>= 1;
                    self.framebuffer[off + 2] >>= 1;
                }
            }
        }
    }
}
