//! The game itself: menus, the tournament, fighting rules and CPU opponents.
//! Walk speeds, jump and attack lengths, the round clock and the screen flow were
//! timed from the 1987 arcade original; drawing and sound live in other modules.

use super::audio::{ArcadeAudio, SoundEvent, SAMPLES_PER_FRAME};

pub use super::canvas::{FB_HEIGHT, FB_WIDTH, SCREEN_HEIGHT, SCREEN_WIDTH};
pub const FLOOR_Y: f32 = 208.0;
pub const MAX_HP: i32 = 128;

/// Frames the flag of the next country is shown before the versus screen.
pub const VS_FLAG_FRAMES: u32 = 50;
const VS_FACE_FRAMES: u32 = 85;
/// Length of the black "ROUND n" card.
pub const ROUND_CARD_FRAMES: u32 = 55;
/// When "FIGHT!" appears, and when the players get control.
pub const ROUND_FIGHT_CUE: u32 = 85;
const ROUND_INTRO_FRAMES: u32 = 110;
/// Frames per count of the round clock.
const CLOCK_FRAMES: u8 = 19;
/// Each walking speed, in pixels per frame.
const WALK_FWD: f32 = 3.1;
const WALK_BACK: f32 = 3.2;
/// Crouch before leaving the ground, and recovery after landing.
const JUMP_SQUAT: u8 = 4;
const JUMP_LAND: u16 = 2;

pub const COUNTRY_NAMES: [&str; 5] = ["JAPAN", "USA", "CHINA", "ENGLAND", "THAILAND"];

/// How long a basic attack lasts.
pub fn attack_frames(action: ActionKind) -> u16 {
    match action {
        ActionKind::PunchLight => 11,
        ActionKind::PunchMed => 17,
        ActionKind::PunchHeavy => 24,
        ActionKind::KickLight => 13,
        ActionKind::KickMed => 20,
        ActionKind::KickHeavy => 28,
        ActionKind::CrouchPunch => 12,
        ActionKind::CrouchKick => 21,
        _ => 0,
    }
}

/// First and last frame on which a basic attack can connect.
pub fn attack_window(action: ActionKind) -> Option<(u16, u16)> {
    Some(match action {
        ActionKind::PunchLight => (4, 7),
        ActionKind::PunchMed => (7, 12),
        ActionKind::PunchHeavy => (11, 17),
        ActionKind::KickLight => (5, 8),
        ActionKind::KickMed => (8, 13),
        ActionKind::KickHeavy => (12, 19),
        ActionKind::CrouchPunch => (4, 8),
        ActionKind::CrouchKick => (8, 14),
        _ => return None,
    })
}

/// 8-way joystick + six-button arcade layout for one player.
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
    Fireball,
    Uppercut,
    SpinKick,
    HitStun,
    AirKnockback,
    KnockedDown,
    Victory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    Fireball,
    Blade,
    HighShot,
    LowShot,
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
    pub char_id: usize, // index into the roster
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
    /// Frames left crouching before a jump leaves the ground.
    prejump: u8,
    jump_dir: f32,
    gravity: f32,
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
            prejump: 0,
            jump_dir: 0.0,
            gravity: 0.48,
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

    /// Detects Uppercut (`F, D, DF`), Fireball (`D, DF, F`), or SpinKick (`D, DB, B`) in last 20 frames.
    fn detect_special(&self, punch: bool, kick: bool) -> Option<ActionKind> {
        if self.char_id > 1 {
            return None; // Special motion inputs belong to the two playable fighters
        }
        // Chronological sequence of the last 20 samples
        let mut seq = [DirSample::default(); 20];
        let n = self.dir_hist.len();
        for (i, slot) in seq.iter_mut().enumerate() {
            let idx = (self.dir_head + n + 1 + i - 20) % n;
            *slot = self.dir_hist[idx];
        }

        if punch {
            // 1. Uppercut (Dragon Punch): Forward -> Down -> Down-Forward
            let mut st = 0;
            for d in seq {
                match st {
                    0 if d.rel_x > 0 && d.rel_y == 0 => st = 1,
                    1 if d.rel_y > 0 && d.rel_x == 0 => st = 2,
                    2 if d.rel_x > 0 && d.rel_y > 0 => return Some(ActionKind::Uppercut),
                    _ => {}
                }
            }
            // 2. Fireball (Fireball): Down -> Down-Forward -> Forward
            let mut st = 0;
            for d in seq {
                match st {
                    0 if d.rel_y > 0 && d.rel_x == 0 => st = 1,
                    1 if d.rel_y > 0 && d.rel_x > 0 => st = 2,
                    2 if d.rel_x > 0 && d.rel_y == 0 => return Some(ActionKind::Fireball),
                    _ => {}
                }
            }
        }

        if kick {
            // 3. SpinKick Senpukyaku (Hurricane Kick): Down -> Down-Back -> Back
            let mut st = 0;
            for d in seq {
                match st {
                    0 if d.rel_y > 0 && d.rel_x == 0 => st = 1,
                    1 if d.rel_y > 0 && d.rel_x < 0 => st = 2,
                    2 if d.rel_x < 0 && d.rel_y == 0 => return Some(ActionKind::SpinKick),
                    _ => {}
                }
            }
        }
        None
    }
}

/// One stop on the tournament.
#[derive(Clone, Copy, Debug)]
pub struct StageDef {
    pub opponent_char_id: usize,
    pub country_idx: usize,
    pub country_name: &'static str,
}

pub const STAGES: [StageDef; 10] = [
    // Japan
    StageDef { opponent_char_id: 2,  country_idx: 0, country_name: "JAPAN" },
    StageDef { opponent_char_id: 3,  country_idx: 0, country_name: "JAPAN" },
    // USA
    StageDef { opponent_char_id: 4,  country_idx: 1, country_name: "USA" },
    StageDef { opponent_char_id: 5,  country_idx: 1, country_name: "USA" },
    // China
    StageDef { opponent_char_id: 6,  country_idx: 2, country_name: "CHINA" },
    StageDef { opponent_char_id: 7,  country_idx: 2, country_name: "CHINA" },
    // England
    StageDef { opponent_char_id: 8,  country_idx: 3, country_name: "ENGLAND" },
    StageDef { opponent_char_id: 9,  country_idx: 3, country_name: "ENGLAND" },
    // Thailand (Final Bosses)
    StageDef { opponent_char_id: 10, country_idx: 4, country_name: "THAILAND" },
    StageDef { opponent_char_id: 11, country_idx: 4, country_name: "THAILAND" },
];

/// Frame duration for each of the 4 attract-mode phases:
/// 0 = Brick Wall Punch-Through Intro, 1 = Black Title Screen, 2 = Ranking Best 10, 3 = Live AI Demo Fight.
const ATTRACT_PHASE_DURATIONS: [u32; 4] = [210, 240, 220, 460];

/// Stage indices cycled during the Attract Mode live AI vs AI demo fights.
const ATTRACT_DEMO_STAGES: [usize; 5] = [0, 2, 4, 6, 9]; // one per country

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub score: u32,
}

/// The whole game.
pub struct BrawlGame {
    pub audio: ArcadeAudio,
    pub framebuffer: Vec<u8>, // FB_WIDTH * FB_HEIGHT * 4 RGBA
    pub audio_samples: [f32; SAMPLES_PER_FRAME],

    pub free_play: bool,
    pub credits: u8,
    pub mode: GameMode,
    pub mode_timer: u32,
    pub attract_phase: u8,
    pub attract_cycle: usize,
    pub frame_count: u64,
    pub versus_2p: bool,
    pub human_side: usize, // 0 = Kai (P1), 1 = Dario (P2)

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

impl BrawlGame {
    pub fn new(free_play: bool) -> Self {
        let audio = ArcadeAudio::new();
        let leaderboard = [
            HighScoreEntry { initials: ['K', 'A', 'I'], score: 150_000 },
            HighScoreEntry { initials: ['D', 'A', 'R'], score: 120_000 },
            HighScoreEntry { initials: ['A', 'R', 'N'], score: 100_000 },
            HighScoreEntry { initials: ['W', 'E', 'I'], score: 80_000 },
            HighScoreEntry { initials: ['R', 'E', 'V'], score: 50_000 },
        ];

        let mut game = Self {
            audio,
            framebuffer: vec![0u8; FB_WIDTH * FB_HEIGHT * 4],
            audio_samples: [0.0; SAMPLES_PER_FRAME],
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
        game.audio.trigger(SoundEvent::TitleBgm);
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
        self.audio.trigger(SoundEvent::TitleBgm);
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

    /// Advances simulation state and renders one 60 Hz audio frame without redrawing the framebuffer.
    pub fn step_logic(&mut self, inputs: GameInputs) {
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
                let length = if self.versus_2p { VS_FACE_FRAMES } else { VS_FLAG_FRAMES + VS_FACE_FRAMES };
                if self.mode_timer >= length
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
                if self.mode_timer == ROUND_CARD_FRAMES {
                    self.audio.trigger(SoundEvent::StageBgm(self.current_stage_idx));
                }
                if self.mode_timer == ROUND_FIGHT_CUE {
                    self.audio.trigger(SoundEvent::VoiceFight);
                }
                if self.mode_timer >= ROUND_INTRO_FRAMES {
                    self.mode = GameMode::Fighting;
                    self.mode_timer = 0;
                    if !self.audio.music_playing() {
                        self.audio.trigger(SoundEvent::StageBgm(self.current_stage_idx));
                    }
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
                    self.audio.trigger(SoundEvent::TitleBgm);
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
    }

    /// Advances simulation, audio, and redraws the framebuffer (used by tests and single-step).
    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.step_logic(inputs);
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
                self.audio.trigger(SoundEvent::StageBgm(self.current_stage_idx));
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
                self.audio.trigger(SoundEvent::TitleBgm);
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
            FighterState::new(0, 224.0, true, true),      // CPU Kai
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
            // Final Thailand bosses: Niran (8) & Arun (9)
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
        self.audio.set_music_tempo_mult(1.0);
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

        // Round clock
        self.round_subframes += 1;
        if self.round_subframes >= CLOCK_FRAMES {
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
            && self.fighters[0].action != ActionKind::SpinKick
            && self.fighters[1].action != ActionKind::SpinKick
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
        } else if self.mode == GameMode::Fighting
            && (self.fighters[0].hp <= MAX_HP / 4 || self.fighters[1].hp <= MAX_HP / 4)
        {
            self.audio.set_music_tempo_mult(1.14);
        } else {
            self.audio.set_music_tempo_mult(1.0);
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
                | ActionKind::Fireball
                | ActionKind::Uppercut
                | ActionKind::SpinKick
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
        // Ranged projectile users: Kage (3, blades), Arun (11, high and low shots)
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

            if act == ActionKind::Jump && self.fighters[slot].prejump > 0 {
                let f = &mut self.fighters[slot];
                f.prejump -= 1;
                if f.prejump == 0 {
                    let travelling = f.jump_dir != 0.0;
                    f.vx = f.jump_dir * 4.0;
                    f.vy = if travelling { -13.0 } else { -11.4 };
                    f.gravity = 0.85;
                    f.y -= 1.0;
                }
                return;
            }

            // Spawn projectile at windup->active frame!
            if act == ActionKind::Fireball && self.fighters[slot].action_timer == 16 {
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
            // CPU ranged special for Kage / Arun
            let cid = self.fighters[slot].char_id;
            if is_cpu && (cid == 3 || cid == 11) && pad.hp && !self.has_own_projectile(slot) {
                self.start_special_move(slot, ActionKind::Fireball);
                return;
            }
        }

        // Normal attacks (crouching vs standing, 6 buttons: LP, MP, HP, LK, MK, HK)
        if punch_trig || kick_trig {
            if pad.down {
                if punch_trig {
                    self.start_attack(slot, ActionKind::CrouchPunch, false);
                } else {
                    self.start_attack(slot, ActionKind::CrouchKick, true);
                }
            } else if (pad.hp && !prev_pad.hp) || (is_cpu && pad.hp) {
                self.start_attack(slot, ActionKind::PunchHeavy, true);
            } else if (pad.mp && !prev_pad.mp) || (is_cpu && pad.mp) {
                self.start_attack(slot, ActionKind::PunchMed, false);
            } else if (pad.lp && !prev_pad.lp) || (is_cpu && pad.lp) {
                self.start_attack(slot, ActionKind::PunchLight, false);
            } else if (pad.hk && !prev_pad.hk) || (is_cpu && pad.hk) {
                self.start_attack(slot, ActionKind::KickHeavy, true);
            } else if (pad.mk && !prev_pad.mk) || (is_cpu && pad.mk) {
                self.start_attack(slot, ActionKind::KickMed, false);
            } else {
                self.start_attack(slot, ActionKind::KickLight, false);
            }
            return;
        }

        // Jump initiation: crouch first, leave the ground a few frames later
        if pad.up {
            let f = &mut self.fighters[slot];
            f.jump_dir = f32::from(i8::from(pad.right) - i8::from(pad.left));
            f.prejump = JUMP_SQUAT;
            f.vx = 0.0;
            f.vy = 0.0;
            f.action = ActionKind::Jump;
            f.action_timer = 45;
            f.action_total = 45;
            f.hit_registered = false;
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
            let speed = if fwd { WALK_FWD } else { WALK_BACK };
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

    fn start_attack(&mut self, slot: usize, kind: ActionKind, heavy: bool) {
        let frames = attack_frames(kind);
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
            ActionKind::Fireball => {
                if self.has_own_projectile(slot) {
                    self.start_attack(slot, ActionKind::PunchHeavy, true);
                    return;
                }
                self.fighters[slot].action = ActionKind::Fireball;
                self.fighters[slot].action_timer = 24;
                self.fighters[slot].action_total = 24;
                self.fighters[slot].hit_registered = true;
                self.fighters[slot].vx = 0.0;
                if self.fighters[slot].char_id <= 1 {
                    self.audio.trigger(SoundEvent::VoiceFireball);
                } else {
                    self.audio.trigger(SoundEvent::FighterGrunt(true));
                }
            }
            ActionKind::Uppercut => {
                self.fighters[slot].gravity = 0.68;
                self.fighters[slot].action = ActionKind::Uppercut;
                self.fighters[slot].action_timer = 26;
                self.fighters[slot].action_total = 26;
                self.fighters[slot].hit_registered = false;
                self.fighters[slot].invuln_timer = 12;
                self.fighters[slot].vx = dir * 2.5;
                self.fighters[slot].vy = -10.2;
                self.fighters[slot].y -= 1.0;
                self.audio.trigger(SoundEvent::VoiceUppercut);
            }
            ActionKind::SpinKick => {
                self.fighters[slot].gravity = 0.56;
                self.fighters[slot].action = ActionKind::SpinKick;
                self.fighters[slot].action_timer = 28;
                self.fighters[slot].action_total = 28;
                self.fighters[slot].hit_registered = false;
                self.fighters[slot].vx = dir * 4.4;
                self.fighters[slot].vy = -4.6;
                self.fighters[slot].y -= 1.0;
                self.audio.trigger(SoundEvent::VoiceSpinKick);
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
            3 => (ProjectileKind::Blade, 2, 6.2, -56.0, 18),
            11 => {
                let low = rand_bit == 1;
                (
                    if low {
                        ProjectileKind::LowShot
                    } else {
                        ProjectileKind::HighShot
                    },
                    11,
                    6.6,
                    if low { -34.0 } else { -68.0 },
                    34,
                )
            }
            _ => (
                ProjectileKind::Fireball,
                char_id as u8, // Pal 0 (blue/cyan) for Kai, Pal 1 (red/gold) for Dario
                6.0,
                -54.0,
                36, // massive special damage!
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
            let gravity = if f.action == ActionKind::SpinKick && f.action_timer > 10 {
                0.23
            } else {
                f.gravity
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
                        | ActionKind::Uppercut
                        | ActionKind::SpinKick
                ) {
                    // A short recovery on touching down.
                    f.action = ActionKind::Jump;
                    f.prejump = 0;
                    f.action_timer = JUMP_LAND;
                    f.action_total = JUMP_LAND;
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
            ActionKind::Uppercut => Some((58.0, -76.0, 42, false, true)),
            ActionKind::SpinKick => Some((66.0, -52.0, 32, false, true)),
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

        // Basic attacks connect only while the limb is out; air and special moves all the way.
        if let Some((from, to)) = attack_window(act) {
            let f = &self.fighters[atk_slot];
            let elapsed = f.action_total.saturating_sub(f.action_timer);
            if elapsed < from || elapsed > to {
                return;
            }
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

        self.fighters[def_slot].prejump = 0;

        if blocked {
            let chip = if damage >= 30 { 4 } else { 1 };
            self.fighters[def_slot].hp = (self.fighters[def_slot].hp - chip).max(1);
            self.fighters[def_slot].action = if def_pad.down {
                ActionKind::BlockCrouch
            } else {
                ActionKind::BlockStand
            };
            self.fighters[def_slot].action_timer = 9;
            self.fighters[def_slot].action_total = 9;
            self.fighters[def_slot].vx = push_dir * 2.4;
            self.hitstop_frames = 3;
            self.sparks.push(HitSpark {
                x: spark_x,
                y: spark_y,
                large: false,
                timer: 8,
            });
            self.audio.trigger(SoundEvent::Block);
            self.award_score(atk_slot, 100);
        } else {
            // Arun & late bosses deal slightly higher damage; player specials keep punch!
            let final_dmg = if self.fighters[atk_slot].char_id == 11 {
                (damage * 5) / 4
            } else {
                damage
            };
            self.fighters[def_slot].hp = (self.fighters[def_slot].hp - final_dmg).max(0);
            self.hitstop_frames = if final_dmg >= 22 { 5 } else { 4 };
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
                self.fighters[def_slot].gravity = 0.48;
                self.fighters[def_slot].y -= 2.0;
                self.fighters[def_slot].invuln_timer = 24;
                if self.fighters[def_slot].hp <= 0 {
                    self.audio.trigger(SoundEvent::FighterKo(def_slot == 1));
                } else {
                    self.audio.trigger(SoundEvent::HitHeavy);
                }
            } else {
                self.fighters[def_slot].action = ActionKind::HitStun;
                self.fighters[def_slot].action_timer = 12;
                self.fighters[def_slot].action_total = 12;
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
            // High high shot can be ducked under when crouching!
            if p.kind == ProjectileKind::HighShot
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
        self.audio.set_music_tempo_mult(1.0);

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
        for i in 0..2 {
            self.fighters[i].anim_tick = self.fighters[i].anim_tick.wrapping_add(1);
            if self.fighters[i].action_timer > 0 {
                self.fighters[i].action_timer -= 1;
                if self.fighters[i].action == ActionKind::KnockedDown
                    && self.fighters[i].hp <= 0
                    && self.fighters[i].action_timer == 0
                {
                    self.fighters[i].action_timer = 1;
                }
            }
            self.integrate_fighter_physics(i);
            self.fighters[i].x = self.fighters[i].x.clamp(32.0, 592.0);
        }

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
                // Defeated Arun! Champion ending!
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
}
