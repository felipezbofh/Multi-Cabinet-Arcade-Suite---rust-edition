#![allow(dead_code, unused_imports, clippy::all)]
//! Native Rust Mortal Kombat II arcade engine (400x254 RGBA @ 60 Hz).
//! Self-contained — uses only the embedded static graphics & audio modules with zero external ROMs.

use crate::mk_ref::assets::{
    blit_fighter_frame, blit_rgba, draw_mk_text, draw_mk_text_centered, get_anim_frame_id,
    get_anim_len, AssetCache, PaletteTint,
};
use crate::mk_ref::assets_audio::*;
use crate::mk_ref::assets_bg::{NUM_STAGES, STAGES, UI_BG_ATTRACT_CLOUDS, UI_BG_BATTLE_PLAN, UI_BG_CHAR_SELECT};
use crate::mk_ref::assets_spr::*;
use crate::mk_ref::assets_ui::*;
use crate::mk_ref::audio::SoundEngine;

pub const SCREEN_WIDTH: usize = 400;
pub const SCREEN_HEIGHT: usize = 254;
pub const ARENA_WIDTH: f32 = 560.0;
pub const GROUND_Y: f32 = 228.0;
pub const MAX_HEALTH: i32 = 160;
pub const ROUND_SECONDS: i32 = 99;

/// All 14 MK2 fighters in authentic internal FT order (0..11 playable, 12 Kintaro, 13 Shao Kahn).
#[derive(Clone, Copy, Debug)]
pub struct FighterInfo {
    pub id: usize,
    pub name: &'static str,
    pub is_female: bool,
    pub is_boss: bool,
    pub speed: f32,
    pub jump_vy: f32,
    pub proj_name: &'static str,
    pub rush_name: &'static str,
    pub proj_sfx: usize,
    pub rush_sfx: usize,
    pub name_sfx: usize,
    pub win_sfx: usize,
    pub proj_color: (u8, u8, u8),
}

pub const FIGHTERS: [FighterInfo; 14] = [
    FighterInfo {
        id: 0, name: "KUNG LAO", is_female: false, is_boss: false,
        speed: 2.85, jump_vy: -9.8, proj_name: "HAT THROW", rush_name: "WHIRLWIND SPIN",
        proj_sfx: SFX_SPEC_HAT, rush_sfx: SFX_SWING_HEAVY,
        name_sfx: SFX_NAME_KUNGLAO, win_sfx: SFX_WIN_KUNGLAO, proj_color: (180, 220, 255),
    },
    FighterInfo {
        id: 1, name: "LIU KANG", is_female: false, is_boss: false,
        speed: 2.95, jump_vy: -9.9, proj_name: "DRAGON FIRE", rush_name: "BICYCLE KICK",
        proj_sfx: SFX_SPEC_FIREBALL, rush_sfx: SFX_LIUKANG_YELL2,
        name_sfx: SFX_NAME_LIUKANG, win_sfx: SFX_WIN_LIUKANG, proj_color: (255, 120, 32),
    },
    FighterInfo {
        id: 2, name: "JOHNNY CAGE", is_female: false, is_boss: false,
        speed: 2.85, jump_vy: -9.7, proj_name: "GREEN BOLT", rush_name: "SHADOW KICK",
        proj_sfx: SFX_SPEC_FIREBALL, rush_sfx: SFX_SPEC_SHADOW,
        name_sfx: SFX_NAME_CAGE, win_sfx: SFX_WIN_CAGE, proj_color: (64, 245, 96),
    },
    FighterInfo {
        id: 3, name: "BARAKA", is_female: false, is_boss: false,
        speed: 2.75, jump_vy: -9.5, proj_name: "BLADE SPARK", rush_name: "BLADE FURY",
        proj_sfx: SFX_SPEC_LIGHTNING, rush_sfx: SFX_SWING_HEAVY,
        name_sfx: SFX_NAME_BARAKA, win_sfx: SFX_WIN_BARAKA, proj_color: (255, 220, 90),
    },
    FighterInfo {
        id: 4, name: "KITANA", is_female: true, is_boss: false,
        speed: 3.00, jump_vy: -10.0, proj_name: "FAN THROW", rush_name: "FAN WAVE",
        proj_sfx: SFX_SPEC_FAN, rush_sfx: SFX_SPEC_FAN,
        name_sfx: SFX_NAME_KITANA, win_sfx: SFX_WIN_KITANA, proj_color: (100, 185, 255),
    },
    FighterInfo {
        id: 5, name: "MILEENA", is_female: true, is_boss: false,
        speed: 3.05, jump_vy: -10.0, proj_name: "SAI THROW", rush_name: "TELEPORT KICK",
        proj_sfx: SFX_SPEC_FAN, rush_sfx: SFX_SPEC_SHADOW,
        name_sfx: SFX_NAME_MILEENA, win_sfx: SFX_WIN_MILEENA, proj_color: (235, 90, 220),
    },
    FighterInfo {
        id: 6, name: "SHANG TSUNG", is_female: false, is_boss: false,
        speed: 2.75, jump_vy: -9.5, proj_name: "FLAMING SKULL", rush_name: "SOUL SURGE",
        proj_sfx: SFX_SPEC_FIREBALL, rush_sfx: SFX_SPEC_FIREBALL,
        name_sfx: SFX_NAME_TSUNG, win_sfx: SFX_WIN_TSUNG, proj_color: (255, 96, 24),
    },
    FighterInfo {
        id: 7, name: "RAIDEN", is_female: false, is_boss: false,
        speed: 2.80, jump_vy: -9.6, proj_name: "LIGHTNING", rush_name: "TORPEDO FLY",
        proj_sfx: SFX_SPEC_LIGHTNING, rush_sfx: SFX_RAIDEN_YELL,
        name_sfx: SFX_NAME_RAIDEN, win_sfx: SFX_WIN_RAIDEN, proj_color: (120, 225, 255),
    },
    FighterInfo {
        id: 8, name: "SUB-ZERO", is_female: false, is_boss: false,
        speed: 2.85, jump_vy: -9.8, proj_name: "ICE FREEZE", rush_name: "ICE SLIDE",
        proj_sfx: SFX_SPEC_FREEZE, rush_sfx: SFX_SWING_HEAVY,
        name_sfx: SFX_NAME_SUBZERO, win_sfx: SFX_WIN_SUBZERO, proj_color: (100, 230, 255),
    },
    FighterInfo {
        id: 9, name: "REPTILE", is_female: false, is_boss: false,
        speed: 3.00, jump_vy: -9.9, proj_name: "ACID SPIT", rush_name: "FORCE SLIDE",
        proj_sfx: SFX_SPEC_ACID, rush_sfx: SFX_SWING_HEAVY,
        name_sfx: SFX_NAME_REPTILE, win_sfx: SFX_WIN_REPTILE, proj_color: (96, 255, 64),
    },
    FighterInfo {
        id: 10, name: "SCORPION", is_female: false, is_boss: false,
        speed: 2.95, jump_vy: -9.9, proj_name: "SPEAR", rush_name: "TELEPORT PUNCH",
        proj_sfx: SFX_SPEC_SPEAR, rush_sfx: SFX_SPEC_SHADOW,
        name_sfx: SFX_NAME_SCORPION, win_sfx: SFX_WIN_SCORPION, proj_color: (255, 215, 60),
    },
    FighterInfo {
        id: 11, name: "JAX", is_female: false, is_boss: false,
        speed: 2.70, jump_vy: -9.3, proj_name: "ENERGY WAVE", rush_name: "GROUND POUND",
        proj_sfx: SFX_SPEC_LIGHTNING, rush_sfx: SFX_SPEC_QUAKE,
        name_sfx: SFX_NAME_JAX, win_sfx: SFX_WIN_JAX, proj_color: (190, 140, 255),
    },
    FighterInfo {
        id: 12, name: "KINTARO", is_female: false, is_boss: true,
        speed: 2.65, jump_vy: -10.4, proj_name: "SHOKAN FIRE", rush_name: "SHOKAN STOMP",
        proj_sfx: SFX_SPEC_FIREBALL, rush_sfx: SFX_SPEC_QUAKE,
        name_sfx: SFX_WIN_KINTARO, win_sfx: SFX_WIN_KINTARO, proj_color: (255, 110, 20),
    },
    FighterInfo {
        id: 13, name: "SHAO KAHN", is_female: false, is_boss: true,
        speed: 2.90, jump_vy: -9.6, proj_name: "LIGHT SPEAR", rush_name: "SHADOW CHARGE",
        proj_sfx: SFX_SPEC_LIGHTNING, rush_sfx: SFX_SPEC_SHADOW,
        name_sfx: SFX_WIN_SHAOKAHN, win_sfx: SFX_WIN_SHAOKAHN, proj_color: (110, 255, 120),
    },
];

/// Iconic MK2 4x3 Character Select grid order (maps grid slot 0..11 -> fighter_id 0..11).
pub const SELECT_GRID: [usize; 12] = [
    1,  0,  2,  9, // Row 0: Liu Kang, Kung Lao, Johnny Cage, Reptile
    8,  6,  4, 11, // Row 1: Sub-Zero, Shang Tsung, Kitana, Jax
    5,  3, 10,  7, // Row 2: Mileena, Baraka, Scorpion, Raiden
];

/// 5-button Mortal Kombat II player controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FighterPad {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub hp: bool,
    pub lp: bool,
    pub blk: bool,
    pub hk: bool,
    pub lk: bool,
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
    BattlePlan,
    RoundIntro,
    Fighting,
    FinishHim,
    FatalityAnim,
    RoundOver,
    Continue,
    VictoryEnding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Idle,
    WalkFwd,
    WalkBack,
    Crouch,
    Jump,
    BlockStand,
    BlockCrouch,
    HiPunch,
    LoPunch,
    Uppercut,
    HiKick,
    LoKick,
    CrouchKick,
    Sweep,
    Roundhouse,
    JumpPunch,
    JumpKick,
    SpecialProj,
    SpecialRush,
    HitHi,
    HitLo,
    Stumble,
    Knockdown,
    SweepFall,
    Getup,
    Dizzy,
    Victory,
    Decapitated,
}

#[derive(Clone, Copy, Debug)]
struct AttackSpec {
    damage: i32,
    range_x: f32,
    range_y: f32,
    startup: u16,
    active: u16,
    total: u16,
    knockback_x: f32,
    launch_vy: f32,
    is_low: bool,
    is_heavy: bool,
    is_uppercut: bool,
    is_sweep: bool,
}

#[derive(Clone, Debug)]
pub struct FighterState {
    pub fighter_id: usize,
    pub is_p2: bool,
    pub use_p2_pal: bool,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing_right: bool,
    pub health: i32,
    pub trail_health: f32,
    pub rounds_won: u8,
    pub action: Action,
    pub action_timer: u16,
    pub hit_connected: bool,
    pub frozen_timer: u16,
    pub hit_flash: u8,
    pub stun_yanked: u16,
    pub combo_count: u8,
    pub took_damage_this_round: bool,
    pub ai_controlled: bool,
    pub ai_cooldown: u16,
    pub prev_pad: FighterPad,
}

impl FighterState {
    pub fn new(fighter_id: usize, is_p2: bool, use_p2_pal: bool, ai_controlled: bool) -> Self {
        Self {
            fighter_id,
            is_p2,
            use_p2_pal,
            x: if is_p2 { ARENA_WIDTH * 0.5 + 88.0 } else { ARENA_WIDTH * 0.5 - 88.0 },
            y: GROUND_Y,
            vx: 0.0,
            vy: 0.0,
            facing_right: !is_p2,
            health: MAX_HEALTH,
            trail_health: MAX_HEALTH as f32,
            rounds_won: 0,
            action: Action::Idle,
            action_timer: 0,
            hit_connected: false,
            frozen_timer: 0,
            hit_flash: 0,
            stun_yanked: 0,
            combo_count: 0,
            took_damage_this_round: false,
            ai_controlled,
            ai_cooldown: 18,
            prev_pad: FighterPad::default(),
        }
    }

    pub fn is_airborne(&self) -> bool {
        self.y < GROUND_Y - 0.5
    }

    pub fn is_attacking(&self) -> bool {
        matches!(
            self.action,
            Action::HiPunch
                | Action::LoPunch
                | Action::Uppercut
                | Action::HiKick
                | Action::LoKick
                | Action::CrouchKick
                | Action::Sweep
                | Action::Roundhouse
                | Action::JumpPunch
                | Action::JumpKick
                | Action::SpecialProj
                | Action::SpecialRush
        )
    }

    pub fn is_blocking(&self) -> bool {
        matches!(self.action, Action::BlockStand | Action::BlockCrouch)
    }

    pub fn is_hurt_or_down(&self) -> bool {
        matches!(
            self.action,
            Action::HitHi
                | Action::HitLo
                | Action::Stumble
                | Action::Knockdown
                | Action::SweepFall
                | Action::Getup
                | Action::Dizzy
                | Action::Decapitated
        )
    }

    pub fn anim_slot(&self) -> usize {
        match self.action {
            Action::Idle => ANIM_STANCE,
            Action::WalkFwd => ANIM_WALK_FWD,
            Action::WalkBack => ANIM_WALK_BACK,
            Action::Crouch => ANIM_CROUCH,
            Action::Jump => {
                if self.vx.abs() > 0.5 {
                    ANIM_JUMP_FLIP
                } else {
                    ANIM_JUMP_UP
                }
            }
            Action::BlockStand => ANIM_BLOCK_STAND,
            Action::BlockCrouch => ANIM_BLOCK_CROUCH,
            Action::HiPunch => ANIM_HI_PUNCH,
            Action::LoPunch => ANIM_LO_PUNCH,
            Action::Uppercut => ANIM_UPPERCUT,
            Action::HiKick => ANIM_HI_KICK,
            Action::LoKick => ANIM_LO_KICK,
            Action::CrouchKick => ANIM_CROUCH_KICK,
            Action::Sweep => ANIM_SWEEP,
            Action::Roundhouse => ANIM_ROUNDHOUSE,
            Action::JumpPunch => ANIM_JUMP_PUNCH,
            Action::JumpKick => ANIM_JUMP_KICK,
            Action::SpecialProj => ANIM_SPECIAL_CAST,
            Action::SpecialRush => ANIM_SPECIAL_MOVE,
            Action::HitHi => ANIM_HIT_HI,
            Action::HitLo => ANIM_HIT_LO,
            Action::Stumble => ANIM_STUMBLE,
            Action::Knockdown => ANIM_KNOCKDOWN,
            Action::SweepFall => ANIM_SWEEP_FALL,
            Action::Getup => ANIM_GETUP,
            Action::Dizzy => ANIM_DIZZY,
            Action::Victory => ANIM_VICTORY,
            Action::Decapitated => ANIM_DECAP_BODY,
        }
    }
}

/// Authentic MK2 character bios shown during the animated Attract Mode showcase.
const FIGHTER_BIOS: [&[&str]; 12] = [
    &[
        "A FORMER SHAOLIN MONK",
        "AND MEMBER OF THE WHITE",
        "LOTUS SOCIETY. HE IS THE",
        "LAST DESCENDANT OF THE",
        "GREAT KUNG LAO WHO WAS",
        "DEFEATED BY GORO 500",
        "YEARS AGO. HE ENTERS",
        "OUTWORLD TO AVENGE HIS",
        "ANCESTOR.",
    ],
    &[
        "AFTER WINNING THE SHAOLIN",
        "TOURNAMENT FROM SHANG",
        "TSUNG'S CLUTCHES, LIU",
        "KANG RETURNS TO FIND HIS",
        "TEMPLE IN RUINS. HE",
        "TRAVELS TO OUTWORLD TO",
        "STOP SHAO KAHN'S EVIL",
        "SCHEME.",
    ],
    &[
        "FOLLOWING THE FIRST",
        "TOURNAMENT, MOVIE STAR",
        "JOHNNY CAGE VANISHED",
        "FROM THE SET OF HIS",
        "LATEST FILM. HE NOW",
        "JOURNEYS INTO OUTWORLD",
        "TO PROVE HE IS A TRUE",
        "WARRIOR.",
    ],
    &[
        "HE LED THE ATTACK AGAINST",
        "LIU KANG'S SHAOLIN TEMPLE.",
        "BARAKA BELONGS TO A",
        "NOMADIC RACE OF MUTANTS",
        "LIVING IN THE WASTELANDS",
        "OF OUTWORLD. HIS RAZOR",
        "BLADES MAKE HIM DEADLY.",
    ],
    &[
        "HER BEAUTY HIDES HER TRUE",
        "ROLE AS PERSONAL ASSASSIN",
        "FOR SHAO KAHN. SEEN",
        "TALKING TO AN EARTHREALM",
        "WARRIOR, HER MOTIVES HAVE",
        "COME UNDER SUSPICION BY",
        "HER TWIN SISTER MILEENA.",
    ],
    &[
        "SERVING AS AN ASSASSIN",
        "ALONG WITH HER TWIN",
        "SISTER KITANA, MILEENA'S",
        "DAZZLING APPEARANCE",
        "CONCEALS HER HIDEOUS",
        "INTENTIONS. SHAO KAHN",
        "ORDERED HER TO WATCH",
        "KITANA CLOSELY.",
    ],
    &[
        "AFTER LOSING CONTROL OF",
        "THE SHAOLIN TOURNAMENT,",
        "TSUNG PROMISED HIS RULER",
        "SHAO KAHN TO LURE THE",
        "EARTH WARRIORS TO",
        "OUTWORLD. KAHN RESTORED",
        "HIS YOUTH IN RETURN.",
    ],
    &[
        "WATCHING EVENTS UNFOLD",
        "FROM HIGH ABOVE, THE",
        "THUNDER GOD REALIZES THE",
        "GRIM INTENTIONS OF SHAO",
        "KAHN. AFTER WARNING THE",
        "SURVIVING WARRIORS, HE",
        "ENTERS OUTWORLD HIMSELF.",
    ],
    &[
        "THOUGHT TO HAVE BEEN",
        "VANQUISHED IN THE SHAOLIN",
        "TOURNAMENT, SUB-ZERO",
        "MYSTERIOUSLY RETURNS.",
        "IT IS BELIEVED HE",
        "TRAVELLED TO OUTWORLD",
        "TO ONCE AGAIN ATTEMPT TO",
        "ASSASSINATE SHANG TSUNG.",
    ],
    &[
        "AS SHANG TSUNG'S PERSONAL",
        "PROTECTOR, THE ELUSIVE",
        "REPTILE LURKS IN THE",
        "SHADOWS STOPPING ALL WHO",
        "WOULD DO HIS MASTER HARM.",
        "HIS HUMAN FORM DISGUISES",
        "A HORRIFIC CREATURE.",
    ],
    &[
        "THE HELL-SPAWNED SPECTRE",
        "RISES FROM THE NETHEREALM",
        "UPON LEARNING THAT",
        "SUB-ZERO HAS RETURNED.",
        "HE AGAIN STALKS THE",
        "NINJA ASSASSIN ACROSS",
        "OUTWORLD.",
    ],
    &[
        "HIS REAL NAME IS MAJOR",
        "JACKSON BRIGGS, LEADER OF",
        "A TOP U.S. SPECIAL FORCES",
        "UNIT. AFTER RECEIVING A",
        "DISTRESS CALL FROM SONYA,",
        "JAX EMBARKS ON A RESCUE",
        "MISSION INTO OUTWORLD.",
    ],
];

/// Iconic attract-mode live AI vs AI demo matchups: (p1_fighter, p2_fighter, stage_idx).
const ATTRACT_DEMO_MATCHUPS: [(usize, usize, usize); 6] = [
    (8, 3, 7),  // Sub-Zero vs Baraka in Kahn's Arena
    (9, 7, 5),  // Reptile vs Raiden in The Pit II
    (1, 10, 0), // Liu Kang vs Scorpion in The Dead Pool
    (0, 4, 4),  // Kung Lao vs Kitana in The Living Forest
    (2, 5, 2),  // Johnny Cage vs Mileena in The Wasteland
    (6, 11, 3), // Shang Tsung vs Jax in The Kombat Tomb
];

/// Frame duration for each of the 6 animated attract-mode phases.
const ATTRACT_PHASE_DURATIONS: [u16; 6] = [150, 240, 260, 460, 220, 220];

#[derive(Clone, Debug)]
pub struct Projectile {
    pub owner_idx: usize,
    pub fighter_id: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub damage: i32,
    pub color: (u8, u8, u8),
    pub is_freeze: bool,
    pub is_spear: bool,
    pub timer: u16,
    pub origin_x: f32,
}

#[derive(Clone, Debug)]
struct BloodParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u16,
    size: i32,
    color: (u8, u8, u8),
}

pub struct MortalKombatGame {
    pub mode: GameMode,
    pub free_play: bool,
    pub credits: u8,
    pub two_player: bool,
    pub frame_count: u64,
    pub state_timer: u16,
    pub attract_phase: u8,
    pub attract_cycle: usize,
    pub round_num: u8,
    pub round_timer_frames: i32,
    pub stage_idx: usize,
    pub ladder_pos: usize,
    pub ladder_order: [usize; 14],

    // Character select cursors (indices into SELECT_GRID 0..11)
    pub p1_cursor: usize,
    pub p2_cursor: usize,
    pub p1_locked: bool,
    pub p2_locked: bool,
    pub select_move_cd: [u8; 2],

    pub fighters: [FighterState; 2],
    pub projectiles: Vec<Projectile>,
    particles: Vec<BloodParticle>,

    pub camera_x: f32,
    pub shake_timer: u8,
    pub toasty_timer: u16,
    pub sky_darken: u8,
    pub winner_idx: Option<usize>,
    pub was_fatality: bool,
    pub was_flawless: bool,
    pub banner_text: &'static str,
    pub score: u32,
    pub win_streak: u32,

    pub framebuffer: Vec<u8>,
    pub audio_samples: Vec<f32>,
    pub sound: SoundEngine,
    pub assets: AssetCache,

    prev_inputs: GameInputs,
    rng_state: u64,
}

impl MortalKombatGame {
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
            round_num: 1,
            round_timer_frames: ROUND_SECONDS * 60,
            stage_idx: 0,
            ladder_pos: 0,
            ladder_order: [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 1, 12, 13],
            p1_cursor: 0, // Liu Kang
            p2_cursor: 10, // Scorpion
            p1_locked: false,
            p2_locked: false,
            select_move_cd: [0, 0],
            fighters: [
                FighterState::new(1, false, false, false),
                FighterState::new(10, true, false, true),
            ],
            projectiles: Vec::new(),
            particles: Vec::new(),
            camera_x: (ARENA_WIDTH - SCREEN_WIDTH as f32) * 0.5,
            shake_timer: 0,
            toasty_timer: 0,
            sky_darken: 0,
            winner_idx: None,
            was_fatality: false,
            was_flawless: false,
            banner_text: "",
            score: 0,
            win_streak: 0,
            framebuffer: vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            audio_samples: Vec::with_capacity(735),
            sound: SoundEngine::new(),
            assets: AssetCache::new(),
            prev_inputs: GameInputs::default(),
            rng_state: 0x4d4b_3231_9930_0001,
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
        self.ladder_pos = 0;
        self.round_num = 1;
        self.sky_darken = 0;
        self.toasty_timer = 0;
        self.shake_timer = 0;
        self.projectiles.clear();
        self.particles.clear();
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

    fn build_ladder(&mut self, p1_fighter: usize) {
        let mut opp: Vec<usize> = (0..12).filter(|&id| id != p1_fighter).collect();
        // Deterministic shuffle based on frame_count
        for i in (1..opp.len()).rev() {
            let j = (self.next_rand() as usize) % (i + 1);
            opp.swap(i, j);
        }
        // Mirror match at slot 11, Kintaro at 12, Shao Kahn at 13
        for (i, &id) in opp.iter().enumerate() {
            self.ladder_order[i] = id;
        }
        self.ladder_order[11] = p1_fighter;
        self.ladder_order[12] = 12; // Kintaro
        self.ladder_order[13] = 13; // Shao Kahn
        self.ladder_pos = 0;
    }

    pub fn start_char_select(&mut self, two_player: bool) {
        self.two_player = two_player;
        self.mode = GameMode::CharSelect;
        self.state_timer = 0;
        self.p1_locked = false;
        self.p2_locked = false;
        self.select_move_cd = [10, 10];
        self.sound.play_sfx(SFX_UI_START);
        self.sound.play_music(SFX_MUS_SELECT, true);
    }

    pub fn begin_match(&mut self, p1_id: usize, p2_id: usize, stage_idx: usize) {
        self.stage_idx = stage_idx % NUM_STAGES;
        let mirror = p1_id == p2_id;
        self.fighters = [
            FighterState::new(p1_id, false, false, false),
            FighterState::new(p2_id, true, mirror, !self.two_player),
        ];
        self.round_num = 1;
        self.begin_round();
    }

    pub fn begin_round(&mut self) {
        self.mode = GameMode::RoundIntro;
        self.state_timer = 0;
        self.round_timer_frames = ROUND_SECONDS * 60;
        self.projectiles.clear();
        self.particles.clear();
        self.sky_darken = 0;
        self.toasty_timer = 0;
        self.shake_timer = 0;
        self.winner_idx = None;
        self.was_fatality = false;
        self.was_flawless = false;

        for idx in 0..2 {
            let f = &mut self.fighters[idx];
            f.x = if idx == 0 {
                ARENA_WIDTH * 0.5 - 90.0
            } else {
                ARENA_WIDTH * 0.5 + 90.0
            };
            f.y = GROUND_Y;
            f.vx = 0.0;
            f.vy = 0.0;
            f.facing_right = idx == 0;
            f.health = MAX_HEALTH;
            f.trail_health = MAX_HEALTH as f32;
            f.action = Action::Idle;
            f.action_timer = 0;
            f.hit_connected = false;
            f.frozen_timer = 0;
            f.hit_flash = 0;
            f.stun_yanked = 0;
            f.combo_count = 0;
            f.took_damage_this_round = false;
        }
        self.camera_x = (ARENA_WIDTH - SCREEN_WIDTH as f32) * 0.5;

        let round_sfx = match self.round_num {
            1 => SFX_ANN_ROUND1,
            2 => SFX_ANN_ROUND2,
            3 => SFX_ANN_ROUND3,
            _ => SFX_ANN_ROUND4,
        };
        self.sound.play_announcer(round_sfx);

        // Start stage music
        let mus = match self.stage_idx % 3 {
            0 => SFX_MUS_STAGE_TOMB,
            1 => SFX_MUS_STAGE_TOWER,
            _ => SFX_MUS_STAGE_FOREST,
        };
        self.sound.play_music(mus, true);
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count += 1;

        let coin_edge = (inputs.coin1 && !self.prev_inputs.coin1)
            || (inputs.coin2 && !self.prev_inputs.coin2);
        if coin_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.sound.play_sfx(SFX_UI_COIN);
        }

        let start1_edge = inputs.start1 && !self.prev_inputs.start1;
        let start2_edge = inputs.start2 && !self.prev_inputs.start2;
        let p1_confirm = start1_edge
            || (inputs.p1.hp && !self.prev_inputs.p1.hp)
            || (inputs.p1.lp && !self.prev_inputs.p1.lp);
        let p2_confirm = start2_edge
            || (inputs.p2.hp && !self.prev_inputs.p2.hp)
            || (inputs.p2.lp && !self.prev_inputs.p2.lp);

        if self.shake_timer > 0 {
            self.shake_timer -= 1;
        }
        if self.toasty_timer > 0 {
            self.toasty_timer -= 1;
        }

        match self.mode {
            GameMode::Attract => {
                self.step_attract(start1_edge, start2_edge, p1_confirm);
            }

            GameMode::CharSelect => {
                self.state_timer = self.state_timer.saturating_add(1);
                if !self.two_player && start2_edge {
                    if self.free_play || self.credits >= 1 {
                        if !self.free_play {
                            self.credits -= 1;
                        }
                        self.two_player = true;
                        self.sound.play_sfx(SFX_UI_START);
                    }
                }
                self.step_char_select(inputs, p1_confirm, p2_confirm);
            }

            GameMode::BattlePlan => {
                self.state_timer = self.state_timer.saturating_add(1);
                if self.state_timer >= 150 || (self.state_timer >= 20 && p1_confirm) {
                    let p1_id = SELECT_GRID[self.p1_cursor];
                    let p2_id = self.ladder_order[self.ladder_pos];
                    let st = if p2_id == 13 || p2_id == 12 {
                        7 // Kahn's Arena for Kintaro & Shao Kahn
                    } else {
                        self.ladder_pos % NUM_STAGES
                    };
                    self.begin_match(p1_id, p2_id, st);
                }
            }

            GameMode::RoundIntro => {
                self.state_timer = self.state_timer.saturating_add(1);
                self.update_idle_anim(0);
                self.update_idle_anim(1);
                if self.state_timer == 68 {
                    self.sound.play_announcer(SFX_ANN_FIGHT);
                }
                if self.state_timer >= 102 {
                    self.mode = GameMode::Fighting;
                    self.state_timer = 0;
                }
            }

            GameMode::Fighting => {
                self.step_combat(inputs, false);
            }

            GameMode::FinishHim => {
                self.state_timer = self.state_timer.saturating_add(1);
                self.sky_darken = self.sky_darken.saturating_add(5).min(115);
                self.step_combat(inputs, true);
                // Timeout Finish Him window -> standard round win
                if self.mode == GameMode::FinishHim && self.state_timer >= 260 {
                    let loser = 1 - self.winner_idx.unwrap_or(0);
                    self.fighters[loser].action = Action::Knockdown;
                    self.fighters[loser].action_timer = 0;
                    self.finish_round_victory(self.winner_idx.unwrap_or(0), false);
                }
            }

            GameMode::FatalityAnim => {
                self.state_timer = self.state_timer.saturating_add(1);
                self.sky_darken = self.sky_darken.saturating_add(6).min(175);
                self.update_particles();
                for i in 0..2 {
                    if self.fighters[i].hit_flash > 0 {
                        self.fighters[i].hit_flash -= 1;
                    }
                    let target = self.fighters[i].health as f32;
                    if self.fighters[i].trail_health > target {
                        self.fighters[i].trail_health = (self.fighters[i].trail_health - 1.5).max(target);
                    }
                    self.fighters[i].action_timer = self.fighters[i].action_timer.saturating_add(1);
                    if self.fighters[i].y < GROUND_Y || self.fighters[i].vy < 0.0 {
                        self.fighters[i].y += self.fighters[i].vy;
                        self.fighters[i].vy += 0.55;
                        if self.fighters[i].y >= GROUND_Y {
                            self.fighters[i].y = GROUND_Y;
                            self.fighters[i].vy = 0.0;
                        }
                    }
                    if self.fighters[i].action == Action::Decapitated && self.state_timer < 40 && (self.state_timer % 3 == 0) {
                        self.spawn_blood(self.fighters[i].x, self.fighters[i].y - 82.0, 6, 1.3);
                    }
                }
                if self.state_timer == 35 {
                    self.sound.play_announcer(SFX_ANN_FATALITY);
                }
                if self.state_timer >= 125 {
                    let w = self.winner_idx.unwrap_or(0);
                    self.finish_round_victory(w, true);
                }
            }

            GameMode::RoundOver => {
                self.state_timer = self.state_timer.saturating_add(1);
                self.update_particles();
                let w_idx = self.winner_idx.unwrap_or(0);

                for i in 0..2 {
                    if self.fighters[i].hit_flash > 0 {
                        self.fighters[i].hit_flash -= 1;
                    }
                    let target = self.fighters[i].health as f32;
                    if self.fighters[i].trail_health > target {
                        self.fighters[i].trail_health = (self.fighters[i].trail_health - 1.8).max(target);
                    }

                    self.fighters[i].action_timer = self.fighters[i].action_timer.saturating_add(1);
                    self.fighters[i].x = (self.fighters[i].x + self.fighters[i].vx)
                        .clamp(42.0, ARENA_WIDTH - 42.0);

                    if self.fighters[i].y < GROUND_Y || self.fighters[i].vy < 0.0 {
                        self.fighters[i].y += self.fighters[i].vy;
                        self.fighters[i].vy += 0.52;
                        if self.fighters[i].y >= GROUND_Y {
                            self.fighters[i].y = GROUND_Y;
                            if i != w_idx && self.fighters[i].vy > 3.6 {
                                // Authentic MK2 KO floor bounce + thud!
                                self.fighters[i].vy = -self.fighters[i].vy * 0.36;
                                self.fighters[i].vx *= 0.48;
                                self.sound.play_sfx(SFX_GROUND_THUD);
                                self.shake_timer = 10;
                            } else {
                                self.fighters[i].vy = 0.0;
                                self.fighters[i].vx *= 0.4;
                                if i != w_idx && self.fighters[i].action == Action::Knockdown {
                                    // Settle into flat fallen pose on the arena floor
                                    self.fighters[i].action = Action::SweepFall;
                                    self.fighters[i].action_timer = 40;
                                }
                            }
                        }
                    } else {
                        self.fighters[i].vx *= 0.78;
                    }
                }

                // Smoothly follow both fighters as the defeated fighter flies back
                let mid_x = (self.fighters[0].x + self.fighters[1].x) * 0.5;
                let target_cam = (mid_x - SCREEN_WIDTH as f32 * 0.5).clamp(0.0, ARENA_WIDTH - SCREEN_WIDTH as f32);
                self.camera_x += (target_cam - self.camera_x) * 0.14;

                // Winner strikes Victory pose & announcer calls "<WINNER> WINS" once KO lands
                if self.state_timer == 26 && !self.was_fatality {
                    self.fighters[w_idx].action = Action::Victory;
                    self.fighters[w_idx].action_timer = 0;
                    self.fighters[w_idx].vx = 0.0;
                    let win_fid = self.fighters[w_idx].fighter_id;
                    self.sound.play_announcer(FIGHTERS[win_fid].win_sfx);
                    self.sound.play_music(SFX_MUS_VICTORY, false);
                }
                if self.state_timer == 104 && self.was_flawless {
                    self.sound.play_announcer(SFX_ANN_FLAWLESS);
                }
                if self.state_timer >= 195 || (self.state_timer >= 100 && start1_edge) {
                    let w = w_idx;
                    if self.fighters[w].rounds_won >= 2 {
                        if self.two_player {
                            self.start_char_select(true);
                        } else if w == 0 {
                            self.win_streak += 1;
                            self.score += 10_000 + if self.was_flawless { 5_000 } else { 0 } + if self.was_fatality { 5_000 } else { 0 };
                            if self.ladder_pos + 1 >= self.ladder_order.len() {
                                self.mode = GameMode::VictoryEnding;
                                self.state_timer = 0;
                                self.sound.play_music(SFX_MUS_VICTORY, false);
                                self.sound.play_announcer(SFX_ANN_EXCELLENT);
                            } else {
                                self.ladder_pos += 1;
                                self.mode = GameMode::BattlePlan;
                                self.state_timer = 0;
                                self.sound.play_music(SFX_MUS_BATTLEPLAN, false);
                            }
                        } else {
                            self.mode = GameMode::Continue;
                            self.state_timer = 0;
                            self.sound.play_announcer(SFX_KAHN_LAUGH);
                        }
                    } else {
                        self.round_num += 1;
                        self.begin_round();
                    }
                }
            }

            GameMode::Continue => {
                self.state_timer = self.state_timer.saturating_add(1);
                if p1_confirm {
                    if self.free_play || self.credits >= 1 {
                        if !self.free_play {
                            self.credits -= 1;
                        }
                        let p1_id = self.fighters[0].fighter_id;
                        let p2_id = self.fighters[1].fighter_id;
                        let st = self.stage_idx;
                        self.begin_match(p1_id, p2_id, st);
                    }
                } else if self.state_timer >= 600 {
                    self.reset();
                }
            }

            GameMode::VictoryEnding => {
                self.state_timer = self.state_timer.saturating_add(1);
                if self.state_timer >= 420 || (self.state_timer >= 60 && p1_confirm) {
                    self.reset();
                }
            }
        }

        self.prev_inputs = inputs;
        self.render();
        self.sound.render_frame(&mut self.audio_samples);
    }

    fn step_attract(&mut self, start1_edge: bool, start2_edge: bool, p1_confirm: bool) {
        // Any start / attack button immediately exits attract into Character Select
        if start1_edge || p1_confirm {
            if self.free_play || self.credits >= 1 {
                if !self.free_play {
                    self.credits -= 1;
                }
                self.sky_darken = 0;
                self.projectiles.clear();
                self.particles.clear();
                self.start_char_select(false);
                return;
            }
        } else if start2_edge {
            if self.free_play || self.credits >= 2 {
                if !self.free_play {
                    self.credits -= 2;
                }
                self.sky_darken = 0;
                self.projectiles.clear();
                self.particles.clear();
                self.start_char_select(true);
                return;
            }
        }

        let phase = (self.attract_phase as usize).min(ATTRACT_PHASE_DURATIONS.len() - 1);

        // Phase entry triggers
        if self.state_timer == 0 {
            if phase == 3 {
                self.setup_attract_demo();
            } else {
                self.projectiles.clear();
                self.particles.clear();
                self.sky_darken = 0;
            }
        }
        if phase == 0 && self.state_timer == 14 {
            self.sound.play_sfx(SFX_GONG_INTRO);
        }

        // Phase 3: live AI vs AI demo combat
        if phase == 3 {
            if self.state_timer < 36 {
                self.update_idle_anim(0);
                self.update_idle_anim(1);
                if self.state_timer == 12 {
                    self.sound.play_announcer(SFX_ANN_FIGHT);
                }
            } else {
                self.step_demo_combat();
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

    fn setup_attract_demo(&mut self) {
        let (p1_id, p2_id, st) = ATTRACT_DEMO_MATCHUPS[self.attract_cycle % ATTRACT_DEMO_MATCHUPS.len()];
        self.stage_idx = st % NUM_STAGES;
        self.fighters = [
            FighterState::new(p1_id, false, false, true),
            FighterState::new(p2_id, true, p1_id == p2_id, true),
        ];
        self.fighters[0].x = ARENA_WIDTH * 0.5 - 88.0;
        self.fighters[1].x = ARENA_WIDTH * 0.5 + 88.0;
        self.camera_x = (ARENA_WIDTH - SCREEN_WIDTH as f32) * 0.5;
        self.round_timer_frames = ROUND_SECONDS * 60;
        self.projectiles.clear();
        self.particles.clear();
        self.sky_darken = 0;
        self.toasty_timer = 0;
        self.shake_timer = 0;
    }

    fn step_demo_combat(&mut self) {
        if self.round_timer_frames > 0 {
            self.round_timer_frames -= 1;
        }
        let pad0 = self.compute_ai_pad_for(0);
        let pad1 = self.compute_ai_pad_for(1);
        let pads = [pad0, pad1];

        for i in 0..2 {
            let opp_x = self.fighters[1 - i].x;
            let f = &mut self.fighters[i];
            if !f.is_airborne() && !f.is_attacking() && !f.is_hurt_or_down() && f.frozen_timer == 0 {
                f.facing_right = opp_x >= f.x;
            }
        }
        for i in 0..2 {
            self.step_fighter(i, pads[i]);
        }

        let dist = self.fighters[1].x - self.fighters[0].x;
        let min_sep = 38.0f32;
        if dist.abs() < min_sep && (self.fighters[0].y - self.fighters[1].y).abs() < 60.0 {
            let push = (min_sep - dist.abs()) * 0.5;
            if dist >= 0.0 {
                self.fighters[0].x -= push;
                self.fighters[1].x += push;
            } else {
                self.fighters[0].x += push;
                self.fighters[1].x -= push;
            }
        }
        for i in 0..2 {
            self.fighters[i].x = self.fighters[i].x.clamp(42.0, ARENA_WIDTH - 42.0);
        }

        let mid_x = (self.fighters[0].x + self.fighters[1].x) * 0.5;
        let target_cam = (mid_x - SCREEN_WIDTH as f32 * 0.5).clamp(0.0, ARENA_WIDTH - SCREEN_WIDTH as f32);
        self.camera_x += (target_cam - self.camera_x) * 0.16;

        // Resolve melee & projectile hits while preventing demo from leaving Attract mode
        self.fighters[0].health = self.fighters[0].health.max(32);
        self.fighters[1].health = self.fighters[1].health.max(32);
        self.resolve_melee_hit(0, 1, false);
        self.resolve_melee_hit(1, 0, false);
        self.step_projectiles(false);
        self.update_particles();

        // Keep mode pinned to Attract in case a heavy hit dropped health to 0
        self.mode = GameMode::Attract;
        self.fighters[0].health = self.fighters[0].health.max(18);
        self.fighters[1].health = self.fighters[1].health.max(18);

        for i in 0..2 {
            let f = &mut self.fighters[i];
            let target = f.health as f32;
            if f.trail_health > target {
                f.trail_health = (f.trail_health - 0.85).max(target);
            } else {
                f.trail_health = target;
            }
        }
    }

    fn step_char_select(&mut self, inputs: GameInputs, p1_confirm: bool, p2_confirm: bool) {
        let pads = [inputs.p1, inputs.p2];
        for p in 0..2 {
            if p == 1 && !self.two_player {
                continue;
            }
            if self.select_move_cd[p] > 0 {
                self.select_move_cd[p] -= 1;
            }
            let locked = if p == 0 { self.p1_locked } else { self.p2_locked };
            if locked {
                continue;
            }
            let cursor = if p == 0 { &mut self.p1_cursor } else { &mut self.p2_cursor };
            let pad = pads[p];
            if self.select_move_cd[p] == 0 {
                let mut col = (*cursor % 4) as i32;
                let mut row = (*cursor / 4) as i32;
                let mut moved = false;
                if pad.left {
                    col = (col + 3) % 4;
                    moved = true;
                } else if pad.right {
                    col = (col + 1) % 4;
                    moved = true;
                } else if pad.up {
                    row = (row + 2) % 3;
                    moved = true;
                } else if pad.down {
                    row = (row + 1) % 3;
                    moved = true;
                }
                if moved {
                    *cursor = (row as usize) * 4 + (col as usize);
                    self.select_move_cd[p] = 10;
                    self.sound.play_sfx(SFX_UI_MOVE);
                }
            }
        }

        if !self.p1_locked && p1_confirm && self.state_timer > 10 {
            self.p1_locked = true;
            let fid = SELECT_GRID[self.p1_cursor];
            self.sound.play_sfx(SFX_UI_SELECT);
            self.sound.play_announcer(FIGHTERS[fid].name_sfx);
            if !self.two_player {
                self.build_ladder(fid);
                self.state_timer = 1000;
            }
        }
        if self.two_player && !self.p2_locked && p2_confirm && self.state_timer > 10 {
            self.p2_locked = true;
            let fid = SELECT_GRID[self.p2_cursor];
            self.sound.play_sfx(SFX_UI_SELECT);
            self.sound.play_announcer(FIGHTERS[fid].name_sfx);
        }

        if !self.two_player && self.p1_locked && self.state_timer >= 1045 {
            self.mode = GameMode::BattlePlan;
            self.state_timer = 0;
            self.sound.play_music(SFX_MUS_BATTLEPLAN, false);
        } else if self.two_player && self.p1_locked && self.p2_locked {
            if self.state_timer < 1000 {
                self.state_timer = 1000;
            } else if self.state_timer >= 1045 {
                let p1_id = SELECT_GRID[self.p1_cursor];
                let p2_id = SELECT_GRID[self.p2_cursor];
                let st = (self.frame_count as usize) % NUM_STAGES;
                self.begin_match(p1_id, p2_id, st);
            }
        }
    }

    fn update_idle_anim(&mut self, idx: usize) {
        self.fighters[idx].action = Action::Idle;
        self.fighters[idx].action_timer = self.fighters[idx].action_timer.wrapping_add(1);
    }

    fn step_combat(&mut self, inputs: GameInputs, is_finish_window: bool) {
        if !is_finish_window {
            if self.round_timer_frames > 0 {
                self.round_timer_frames -= 1;
            } else {
                // Time over!
                let w = if self.fighters[0].health >= self.fighters[1].health {
                    0
                } else {
                    1
                };
                self.finish_round_victory(w, false);
                return;
            }
        }

        let ai_pad = if self.fighters[1].ai_controlled && !is_finish_window {
            self.compute_ai_pad()
        } else {
            FighterPad::default()
        };
        let pads = [
            inputs.p1,
            if self.fighters[1].ai_controlled {
                ai_pad
            } else {
                inputs.p2
            },
        ];

        // Update facing when grounded & idle/walking/crouching/blocking
        for i in 0..2 {
            let opp_x = self.fighters[1 - i].x;
            let f = &mut self.fighters[i];
            if !f.is_airborne() && !f.is_attacking() && !f.is_hurt_or_down() && f.frozen_timer == 0 {
                f.facing_right = opp_x >= f.x;
            }
        }

        // Process each fighter
        for i in 0..2 {
            if is_finish_window && Some(i) != self.winner_idx {
                // Defeated fighter sways dizzy waiting for Fatality!
                let f = &mut self.fighters[i];
                f.action = Action::Dizzy;
                f.action_timer = f.action_timer.wrapping_add(1);
                f.vx = 0.0;
                f.vy = 0.0;
                f.y = GROUND_Y;
                continue;
            }
            self.step_fighter(i, pads[i]);
        }

        // Pushbox separation so fighters don't overlap on the ground
        let dist = self.fighters[1].x - self.fighters[0].x;
        let min_sep = 38.0f32;
        if dist.abs() < min_sep && (self.fighters[0].y - self.fighters[1].y).abs() < 60.0 {
            let push = (min_sep - dist.abs()) * 0.5;
            if dist >= 0.0 {
                self.fighters[0].x -= push;
                self.fighters[1].x += push;
            } else {
                self.fighters[0].x += push;
                self.fighters[1].x -= push;
            }
        }

        for i in 0..2 {
            self.fighters[i].x = self.fighters[i].x.clamp(42.0, ARENA_WIDTH - 42.0);
        }

        // Camera smoothly tracks midpoint of both fighters
        let mid_x = (self.fighters[0].x + self.fighters[1].x) * 0.5;
        let target_cam = (mid_x - SCREEN_WIDTH as f32 * 0.5).clamp(0.0, ARENA_WIDTH - SCREEN_WIDTH as f32);
        self.camera_x += (target_cam - self.camera_x) * 0.16;

        // Resolve melee hits
        self.resolve_melee_hit(0, 1, is_finish_window);
        if self.mode == GameMode::Fighting || self.mode == GameMode::FinishHim {
            self.resolve_melee_hit(1, 0, is_finish_window);
        }

        // Update projectiles & projectile collisions
        self.step_projectiles(is_finish_window);
        self.update_particles();

        // Health drain trail
        for i in 0..2 {
            let f = &mut self.fighters[i];
            let target = f.health as f32;
            if f.trail_health > target {
                f.trail_health = (f.trail_health - 0.85).max(target);
            } else {
                f.trail_health = target;
            }
        }
    }

    fn step_fighter(&mut self, idx: usize, pad: FighterPad) {
        let info = FIGHTERS[self.fighters[idx].fighter_id];
        let prev = self.fighters[idx].prev_pad;
        let hp_edge = pad.hp && !prev.hp;
        let lp_edge = pad.lp && !prev.lp;
        let hk_edge = pad.hk && !prev.hk;
        let lk_edge = pad.lk && !prev.lk;
        self.fighters[idx].prev_pad = pad;

        if self.fighters[idx].hit_flash > 0 {
            self.fighters[idx].hit_flash -= 1;
        }
        if self.fighters[idx].frozen_timer > 0 {
            self.fighters[idx].frozen_timer -= 1;
            return;
        }
        if self.fighters[idx].stun_yanked > 0 {
            self.fighters[idx].stun_yanked -= 1;
            let opp_x = self.fighters[1 - idx].x;
            let pull_dir = if opp_x > self.fighters[idx].x { 1.0 } else { -1.0 };
            if (opp_x - self.fighters[idx].x).abs() > 48.0 {
                self.fighters[idx].x += pull_dir * 7.5;
            }
            self.fighters[idx].action = Action::Stumble;
            self.fighters[idx].action_timer = self.fighters[idx].action_timer.wrapping_add(1);
            return;
        }

        self.fighters[idx].action_timer = self.fighters[idx].action_timer.saturating_add(1);
        let timer = self.fighters[idx].action_timer;
        let airborne = self.fighters[idx].is_airborne();

        // Physics
        self.fighters[idx].x += self.fighters[idx].vx;
        if airborne || self.fighters[idx].vy < 0.0 {
            self.fighters[idx].y += self.fighters[idx].vy;
            self.fighters[idx].vy += 0.54;
            if self.fighters[idx].y >= GROUND_Y {
                self.fighters[idx].y = GROUND_Y;
                self.fighters[idx].vy = 0.0;
                self.fighters[idx].vx = 0.0;
                match self.fighters[idx].action {
                    Action::Knockdown => {
                        self.sound.play_sfx(SFX_GROUND_THUD);
                        self.shake_timer = 8;
                        self.fighters[idx].action = Action::Getup;
                        self.fighters[idx].action_timer = 0;
                    }
                    Action::Jump | Action::JumpPunch | Action::JumpKick => {
                        self.fighters[idx].action = Action::Idle;
                        self.fighters[idx].action_timer = 0;
                    }
                    _ => {}
                }
            }
        } else {
            self.fighters[idx].vx *= 0.80;
        }

        // Active state completion
        let act = self.fighters[idx].action;
        if self.fighters[idx].is_attacking() {
            let spec = attack_spec(act);
            // Spawn projectile on startup frame!
            if act == Action::SpecialProj && timer == spec.startup && !self.fighters[idx].hit_connected {
                self.fighters[idx].hit_connected = true;
                self.spawn_projectile(idx);
            }
            // Rush special movement
            if act == Action::SpecialRush && timer >= 3 && timer <= spec.startup + spec.active {
                let dir = if self.fighters[idx].facing_right { 1.0 } else { -1.0 };
                self.fighters[idx].vx = dir * 5.6;
            }
            if timer >= spec.total {
                self.fighters[idx].action = if self.fighters[idx].is_airborne() {
                    Action::Jump
                } else {
                    Action::Idle
                };
                self.fighters[idx].action_timer = 0;
                self.fighters[idx].hit_connected = false;
            }
            return;
        }

        match act {
            Action::HitHi | Action::HitLo | Action::Stumble => {
                if timer >= 16 {
                    self.fighters[idx].action = Action::Idle;
                    self.fighters[idx].action_timer = 0;
                }
                return;
            }
            Action::Knockdown => {
                if !self.fighters[idx].is_airborne() && timer >= 28 {
                    self.fighters[idx].action = Action::Getup;
                    self.fighters[idx].action_timer = 0;
                }
                return;
            }
            Action::SweepFall => {
                if timer >= 24 {
                    self.fighters[idx].action = Action::Getup;
                    self.fighters[idx].action_timer = 0;
                }
                return;
            }
            Action::Getup => {
                if timer >= 18 {
                    self.fighters[idx].action = Action::Idle;
                    self.fighters[idx].action_timer = 0;
                }
                return;
            }
            Action::Dizzy | Action::Victory | Action::Decapitated => return,
            _ => {}
        }

        // Airborne attacks
        if self.fighters[idx].is_airborne() {
            if hp_edge || lp_edge {
                self.start_attack(idx, Action::JumpPunch, SFX_SWING_LIGHT);
            } else if hk_edge || lk_edge {
                self.start_attack(idx, Action::JumpKick, SFX_SWING_HEAVY);
            }
            return;
        }

        // Grounded inputs
        let facing_r = self.fighters[idx].facing_right;
        let forward = (facing_r && pad.right) || (!facing_r && pad.left);
        let backward = (facing_r && pad.left) || (!facing_r && pad.right);

        // Dedicated Block button (MK2 hallmark!)
        if pad.blk {
            self.fighters[idx].vx = 0.0;
            self.fighters[idx].action = if pad.down {
                Action::BlockCrouch
            } else {
                Action::BlockStand
            };
            return;
        }

        // Special moves:
        // 1) Projectile: (HP + LP) chord OR (Down + Forward + LP/HP)
        // 2) Signature Rush/Dash Special: (HK + LK) chord OR (Back + Forward / Down + Forward + HK/LK)
        let proj_trigger = (pad.hp && lp_edge)
            || (pad.lp && hp_edge)
            || (pad.down && forward && (lp_edge || hp_edge));
        let rush_trigger = (pad.hk && lk_edge)
            || (pad.lk && hk_edge)
            || (pad.down && backward && (lk_edge || hk_edge));

        if proj_trigger {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::SpecialProj, info.proj_sfx);
            return;
        }
        if rush_trigger {
            self.start_attack(idx, Action::SpecialRush, info.rush_sfx);
            if self.fighters[idx].fighter_id == 11 {
                // Jax Ground Pound shockwave!
                self.shake_timer = 14;
            }
            return;
        }

        // Directional & standard normal attacks
        if pad.down && hp_edge {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::Uppercut, SFX_SWING_HEAVY);
            return;
        }
        if backward && lk_edge {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::Sweep, SFX_SWING_HEAVY);
            return;
        }
        if backward && hk_edge {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::Roundhouse, SFX_SWING_HEAVY);
            return;
        }
        if pad.down && (lk_edge || hk_edge) {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::CrouchKick, SFX_SWING_LIGHT);
            return;
        }
        if hp_edge {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::HiPunch, SFX_SWING_LIGHT);
            return;
        }
        if lp_edge {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::LoPunch, SFX_SWING_LIGHT);
            return;
        }
        if hk_edge {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::HiKick, SFX_SWING_HEAVY);
            return;
        }
        if lk_edge {
            self.fighters[idx].vx = 0.0;
            self.start_attack(idx, Action::LoKick, SFX_SWING_LIGHT);
            return;
        }

        // Jump
        if pad.up {
            self.fighters[idx].vy = info.jump_vy;
            self.fighters[idx].vx = if pad.right {
                info.speed * 1.18
            } else if pad.left {
                -info.speed * 1.18
            } else {
                0.0
            };
            self.fighters[idx].action = Action::Jump;
            self.fighters[idx].action_timer = 0;
            self.sound.play_sfx(SFX_JUMP_WHOOSH);
            return;
        }

        // Crouch / Walk / Idle
        if pad.down {
            self.fighters[idx].vx = 0.0;
            self.fighters[idx].action = Action::Crouch;
        } else if forward {
            self.fighters[idx].vx = if facing_r { info.speed } else { -info.speed };
            self.fighters[idx].action = Action::WalkFwd;
        } else if backward {
            self.fighters[idx].vx = if facing_r { -info.speed * 0.85 } else { info.speed * 0.85 };
            self.fighters[idx].action = Action::WalkBack;
        } else {
            self.fighters[idx].vx = 0.0;
            self.fighters[idx].action = Action::Idle;
        }
    }

    fn start_attack(&mut self, idx: usize, act: Action, sfx: usize) {
        self.fighters[idx].action = act;
        self.fighters[idx].action_timer = 0;
        self.fighters[idx].hit_connected = false;
        self.sound.play_sfx(sfx);
    }

    fn spawn_projectile(&mut self, owner_idx: usize) {
        let f = &self.fighters[owner_idx];
        let info = FIGHTERS[f.fighter_id];
        let dir = if f.facing_right { 1.0 } else { -1.0 };
        let speed = match f.fighter_id {
            10 => 7.2, // Scorpion Spear fast!
            8 => 5.6,  // Sub-Zero Ice Blast
            _ => 6.2,
        };
        let is_freeze = f.fighter_id == 8;
        let is_spear = f.fighter_id == 10;
        self.projectiles.push(Projectile {
            owner_idx,
            fighter_id: f.fighter_id,
            x: f.x + dir * 32.0,
            y: f.y - 78.0,
            vx: dir * speed,
            damage: if is_freeze { 6 } else if is_spear { 10 } else { 18 },
            color: info.proj_color,
            is_freeze,
            is_spear,
            timer: 0,
            origin_x: f.x + dir * 20.0,
        });
    }

    fn resolve_melee_hit(&mut self, atk_idx: usize, def_idx: usize, is_finish_window: bool) {
        let act = self.fighters[atk_idx].action;
        if !self.fighters[atk_idx].is_attacking() || act == Action::SpecialProj {
            return;
        }
        if self.fighters[atk_idx].hit_connected {
            return;
        }
        let spec = attack_spec(act);
        let t = self.fighters[atk_idx].action_timer;
        if t < spec.startup || t > spec.startup + spec.active {
            return;
        }

        let ax = self.fighters[atk_idx].x;
        let ay = self.fighters[atk_idx].y;
        let afacing = self.fighters[atk_idx].facing_right;
        let dx = self.fighters[def_idx].x - ax;
        let dy = (self.fighters[def_idx].y - ay).abs();

        let in_front = (afacing && dx >= -12.0 && dx <= spec.range_x)
            || (!afacing && dx <= 12.0 && -dx <= spec.range_x);
        if !in_front || dy > spec.range_y {
            return;
        }

        self.fighters[atk_idx].hit_connected = true;

        // Finish Him Fatality trigger!
        if is_finish_window {
            if spec.is_uppercut || act == Action::SpecialRush || spec.is_heavy {
                self.trigger_fatality(atk_idx, def_idx);
            } else {
                self.fighters[def_idx].action = Action::Knockdown;
                self.fighters[def_idx].action_timer = 0;
                self.fighters[def_idx].vy = -6.5;
                self.fighters[def_idx].vx = if afacing { 4.0 } else { -4.0 };
                self.sound.play_sfx(SFX_HIT_HEAVY);
                self.finish_round_victory(atk_idx, false);
            }
            return;
        }

        self.apply_hit(atk_idx, def_idx, spec, afacing);
    }

    fn apply_hit(&mut self, atk_idx: usize, def_idx: usize, spec: AttackSpec, hit_from_left: bool) {
        let dir = if hit_from_left { 1.0 } else { -1.0 };
        let def_blocking = self.fighters[def_idx].is_blocking()
            && self.fighters[def_idx].frozen_timer == 0
            && !(spec.is_low && self.fighters[def_idx].action == Action::BlockStand);

        if def_blocking {
            let chip = if spec.is_heavy { 3 } else { 1 };
            self.fighters[def_idx].health = (self.fighters[def_idx].health - chip).max(1);
            self.fighters[def_idx].vx = dir * 3.0;
            self.sound.play_sfx(SFX_BLOCK_HIT);
            self.spawn_sparks(
                self.fighters[def_idx].x - dir * 14.0,
                self.fighters[def_idx].y - 72.0,
            );
            return;
        }

        let def_info = FIGHTERS[self.fighters[def_idx].fighter_id];
        self.fighters[def_idx].health = (self.fighters[def_idx].health - spec.damage).max(0);
        self.fighters[def_idx].took_damage_this_round = true;
        self.fighters[def_idx].hit_flash = 7;
        self.fighters[def_idx].frozen_timer = 0;
        self.fighters[def_idx].stun_yanked = 0;
        self.fighters[atk_idx].combo_count = self.fighters[atk_idx].combo_count.saturating_add(1);
        if atk_idx == 0 {
            self.score += (spec.damage as u32) * 50;
        }

        // Blood & Hit SFX
        let blood_y = if spec.is_low {
            self.fighters[def_idx].y - 30.0
        } else {
            self.fighters[def_idx].y - 82.0
        };
        self.spawn_blood(
            self.fighters[def_idx].x,
            blood_y,
            if spec.is_uppercut { 18 } else if spec.is_heavy { 10 } else { 5 },
            if spec.is_uppercut { 1.4 } else { 1.0 },
        );

        if spec.is_uppercut {
            self.sound.play_sfx(SFX_HIT_UPPERCUT);
            self.sound.play_sfx(SFX_BLOOD_SPLAT);
            self.shake_timer = 14;
            // Iconic Dan Forden "TOASTY!" easter egg on uppercuts!
            if (self.next_rand() % 3) == 0 && self.toasty_timer == 0 {
                self.toasty_timer = 95;
                self.sound.play_sfx(SFX_TOASTY);
            }
        } else if spec.is_heavy {
            self.sound.play_sfx(SFX_HIT_HEAVY);
            self.shake_timer = 8;
        } else {
            self.sound.play_sfx(if (self.frame_count & 1) == 0 {
                SFX_HIT_FACE
            } else {
                SFX_HIT_MED
            });
        }

        // Fighter hurt vocal
        let hurt_sfx = if def_info.is_female {
            SFX_FEM_HIT1
        } else if matches!(def_info.id, 8 | 9 | 10) {
            SFX_NINJA_HIT
        } else {
            SFX_MALE_HIT1
        };
        if spec.is_heavy || (self.next_rand() % 3) == 0 {
            self.sound.play_sfx(hurt_sfx);
        }

        // Check KO / Finish Him!
        if self.fighters[def_idx].health <= 0 {
            let scream = if def_info.is_female {
                SFX_FEM_SCREAM
            } else if matches!(def_info.id, 8 | 9 | 10) {
                SFX_NINJA_SCREAM
            } else {
                SFX_MALE_SCREAM
            };
            self.sound.play_sfx(scream);

            let is_match_point = self.fighters[atk_idx].rounds_won >= 1;
            if is_match_point && !def_info.is_boss {
                // Enter FINISH HIM! / FINISH HER! window!
                self.mode = GameMode::FinishHim;
                self.state_timer = 0;
                self.winner_idx = Some(atk_idx);
                self.fighters[def_idx].action = Action::Dizzy;
                self.fighters[def_idx].action_timer = 0;
                self.fighters[def_idx].y = GROUND_Y;
                self.fighters[def_idx].vx = 0.0;
                self.fighters[def_idx].vy = 0.0;
                self.sound.play_announcer(if def_info.is_female {
                    SFX_ANN_FINISH_HER
                } else {
                    SFX_ANN_FINISH_HIM
                });
            } else {
                self.fighters[def_idx].action = Action::Knockdown;
                self.fighters[def_idx].action_timer = 0;
                self.fighters[def_idx].vx = dir * 5.2;
                self.fighters[def_idx].vy = -8.2;
                self.finish_round_victory(atk_idx, false);
            }
            return;
        }

        // Knockback / launch physics
        if spec.is_uppercut || spec.launch_vy < -1.0 {
            self.fighters[def_idx].action = Action::Knockdown;
            self.fighters[def_idx].action_timer = 0;
            self.fighters[def_idx].vx = dir * spec.knockback_x;
            self.fighters[def_idx].vy = spec.launch_vy;
        } else if spec.is_sweep {
            self.fighters[def_idx].action = Action::SweepFall;
            self.fighters[def_idx].action_timer = 0;
            self.fighters[def_idx].vx = dir * spec.knockback_x;
        } else {
            self.fighters[def_idx].action = if spec.is_low {
                Action::HitLo
            } else {
                Action::HitHi
            };
            self.fighters[def_idx].action_timer = 0;
            self.fighters[def_idx].vx = dir * spec.knockback_x;
        }
    }

    fn trigger_fatality(&mut self, atk_idx: usize, def_idx: usize) {
        self.mode = GameMode::FatalityAnim;
        self.state_timer = 0;
        self.winner_idx = Some(atk_idx);
        self.was_fatality = true;
        self.shake_timer = 24;
        self.fighters[def_idx].action = Action::Decapitated;
        self.fighters[def_idx].action_timer = 0;
        self.fighters[atk_idx].action = Action::Victory;
        self.fighters[atk_idx].action_timer = 0;
        self.spawn_blood(self.fighters[def_idx].x, self.fighters[def_idx].y - 84.0, 42, 1.8);
        self.sound.play_sfx(SFX_HIT_UPPERCUT);
        self.sound.play_sfx(SFX_BLOOD_SPLAT);
        self.sound.play_music(SFX_MUS_FATALITY, false);
    }

    fn finish_round_victory(&mut self, winner_idx: usize, was_fatality: bool) {
        self.mode = GameMode::RoundOver;
        self.state_timer = 0;
        self.winner_idx = Some(winner_idx);
        self.was_fatality = was_fatality;
        self.was_flawless = !self.fighters[winner_idx].took_damage_this_round
            && self.fighters[winner_idx].health == MAX_HEALTH;
        self.fighters[winner_idx].rounds_won = self.fighters[winner_idx].rounds_won.saturating_add(1);
        self.fighters[winner_idx].vx = 0.0;

        if was_fatality {
            self.fighters[winner_idx].action = Action::Victory;
            self.fighters[winner_idx].action_timer = 0;
            let win_fid = self.fighters[winner_idx].fighter_id;
            self.sound.play_announcer(FIGHTERS[win_fid].win_sfx);
        }
    }

    fn step_projectiles(&mut self, is_finish_window: bool) {
        let mut i = 0;
        while i < self.projectiles.len() {
            self.projectiles[i].x += self.projectiles[i].vx;
            self.projectiles[i].timer += 1;

            let p = self.projectiles[i].clone();
            if p.x < -30.0 || p.x > ARENA_WIDTH + 30.0 || p.timer > 130 {
                self.projectiles.remove(i);
                continue;
            }

            let def_idx = 1 - p.owner_idx;
            let dx = (self.fighters[def_idx].x - p.x).abs();
            let dy = (self.fighters[def_idx].y - 68.0 - p.y).abs();
            if dx < 28.0 && dy < 54.0 {
                self.projectiles.remove(i);
                if is_finish_window {
                    self.trigger_fatality(p.owner_idx, def_idx);
                    return;
                }
                if p.is_freeze && !self.fighters[def_idx].is_blocking() {
                    self.fighters[def_idx].frozen_timer = 110;
                    self.fighters[def_idx].health = (self.fighters[def_idx].health - p.damage).max(1);
                    self.fighters[def_idx].took_damage_this_round = true;
                    self.sound.play_sfx(SFX_SPEC_ICEHIT);
                } else if p.is_spear && !self.fighters[def_idx].is_blocking() {
                    self.fighters[def_idx].stun_yanked = 42;
                    self.fighters[def_idx].health = (self.fighters[def_idx].health - p.damage).max(1);
                    self.fighters[def_idx].took_damage_this_round = true;
                    self.sound.play_sfx(if (self.frame_count & 1) == 0 {
                        SFX_SCORP_GETOVER
                    } else {
                        SFX_SCORP_COMEHERE
                    });
                } else {
                    let spec = AttackSpec {
                        damage: p.damage,
                        range_x: 40.0,
                        range_y: 60.0,
                        startup: 0,
                        active: 1,
                        total: 1,
                        knockback_x: 4.5,
                        launch_vy: 0.0,
                        is_low: false,
                        is_heavy: true,
                        is_uppercut: false,
                        is_sweep: false,
                    };
                    self.apply_hit(p.owner_idx, def_idx, spec, p.vx > 0.0);
                }
                continue;
            }
            i += 1;
        }
    }

    fn spawn_blood(&mut self, x: f32, y: f32, count: usize, scale: f32) {
        for _ in 0..count {
            let rx = ((self.next_rand() % 100) as f32 / 100.0 - 0.5) * 6.5 * scale;
            let ry = -((self.next_rand() % 100) as f32 / 100.0 * 5.8 + 1.4) * scale;
            let shade = 155 + (self.next_rand() % 90) as u8;
            let life = 24 + (self.next_rand() % 22) as u16;
            let size = 2 + (self.next_rand() % 3) as i32;
            self.particles.push(BloodParticle {
                x,
                y,
                vx: rx,
                vy: ry,
                life,
                size,
                color: (shade, 10, 14),
            });
        }
    }

    fn spawn_sparks(&mut self, x: f32, y: f32) {
        for _ in 0..7 {
            let rx = ((self.next_rand() % 100) as f32 / 100.0 - 0.5) * 5.5;
            let ry = ((self.next_rand() % 100) as f32 / 100.0 - 0.5) * 5.5;
            self.particles.push(BloodParticle {
                x,
                y,
                vx: rx,
                vy: ry,
                life: 12,
                size: 2,
                color: (255, 240, 140),
            });
        }
    }

    fn update_particles(&mut self) {
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 0.34;
            if p.y > GROUND_Y {
                p.y = GROUND_Y;
                p.vx *= 0.4;
                p.vy = 0.0;
            }
            if p.life <= 1 {
                self.particles.remove(i);
            } else {
                p.life -= 1;
                i += 1;
            }
        }
    }

    fn compute_ai_pad(&mut self) -> FighterPad {
        self.compute_ai_pad_for(1)
    }

    fn compute_ai_pad_for(&mut self, idx: usize) -> FighterPad {
        let opp = 1 - idx;
        let mut pad = FighterPad::default();
        let dist = self.fighters[opp].x - self.fighters[idx].x;
        let abs_d = dist.abs();
        let toward_left = dist < 0.0;
        let aggro = if self.mode == GameMode::Attract {
            28
        } else {
            (self.ladder_pos as u32 * 4).min(45)
        };

        if self.fighters[idx].ai_cooldown > 0 {
            self.fighters[idx].ai_cooldown -= 1;
        }

        // Block incoming attacks / projectiles reactively
        let opp_attacking = self.fighters[opp].is_attacking() && abs_d < 86.0;
        let incoming_proj = self
            .projectiles
            .iter()
            .any(|pr| pr.owner_idx == opp && (pr.x - self.fighters[idx].x).abs() < 95.0);
        if (opp_attacking || incoming_proj) && (self.next_rand() % 100) < (38 + aggro) {
            pad.blk = true;
            return pad;
        }

        if self.fighters[idx].ai_cooldown == 0 {
            let r = self.next_rand() % 100;
            if abs_d < 64.0 {
                if r < 24 {
                    pad.hp = true;
                } else if r < 44 {
                    pad.hk = true;
                } else if r < 60 {
                    pad.down = true;
                    pad.hp = true; // Uppercut!
                } else if r < 76 {
                    if toward_left {
                        pad.right = true;
                    } else {
                        pad.left = true;
                    }
                    pad.lk = true; // Sweep!
                } else {
                    pad.lp = true;
                }
                self.fighters[idx].ai_cooldown = if self.mode == GameMode::Attract {
                    18
                } else {
                    (26u16).saturating_sub((self.ladder_pos as u16) * 2).max(10)
                };
                return pad;
            } else if abs_d > 115.0 && r < (20 + aggro / 2) {
                // Special projectile or rush!
                if (self.next_rand() & 1) == 0 {
                    pad.hp = true;
                    pad.lp = true;
                } else {
                    pad.hk = true;
                    pad.lk = true;
                }
                self.fighters[idx].ai_cooldown = 34;
                return pad;
            }
        }

        // Approach or space
        if abs_d > 68.0 {
            if toward_left {
                pad.left = true;
            } else {
                pad.right = true;
            }
            if abs_d > 140.0 && (self.next_rand() % 110) == 0 {
                pad.up = true;
            }
        } else if abs_d < 42.0 {
            if toward_left {
                pad.right = true;
            } else {
                pad.left = true;
            }
        }
        pad
    }

    // =========================================================================
    // RENDERING (400 x 254 RGBA)
    // =========================================================================

    pub fn render(&mut self) {
        match self.mode {
            GameMode::Attract => self.render_attract(),
            GameMode::CharSelect => self.render_char_select(),
            GameMode::BattlePlan => self.render_battle_plan(),
            GameMode::Continue => {
                self.render_arena_scene();
                self.render_continue_overlay();
            }
            GameMode::VictoryEnding => self.render_victory_ending(),
            _ => self.render_arena_scene(),
        }

        // Smooth arcade fade-to-black / fade-from-black transitions
        let fade_alpha: u8 = match self.mode {
            GameMode::Attract => {
                let dur = ATTRACT_PHASE_DURATIONS[(self.attract_phase as usize).min(5)];
                if self.state_timer < 14 {
                    (((14 - self.state_timer) as u32 * 255) / 14) as u8
                } else if self.state_timer + 14 > dur {
                    let rem = dur.saturating_sub(self.state_timer);
                    (((14 - rem) as u32 * 255) / 14) as u8
                } else {
                    0
                }
            }
            GameMode::RoundIntro => {
                if self.state_timer < 14 {
                    (((14 - self.state_timer) as u32 * 255) / 14) as u8
                } else {
                    0
                }
            }
            GameMode::RoundOver => {
                if self.state_timer > 180 {
                    (((self.state_timer - 180).min(15) as u32 * 255) / 15) as u8
                } else {
                    0
                }
            }
            _ => 0,
        };
        if fade_alpha > 0 {
            self.fill_rect_alpha(
                0,
                0,
                SCREEN_WIDTH as i32,
                SCREEN_HEIGHT as i32,
                0,
                0,
                0,
                fade_alpha,
            );
        }
    }

    fn blit_scrolling_ui_bg(&mut self, bg_id: usize, scroll_x: usize) {
        let bg = &self.assets.ui_screens[bg_id];
        let sx = scroll_x % SCREEN_WIDTH;
        for y in 0..SCREEN_HEIGHT {
            let row_src = y * SCREEN_WIDTH * 4;
            let row_dst = y * SCREEN_WIDTH * 4;
            let right_px = SCREEN_WIDTH - sx;
            self.framebuffer[row_dst..row_dst + right_px * 4]
                .copy_from_slice(&bg.rgba[row_src + sx * 4..row_src + SCREEN_WIDTH * 4]);
            if sx > 0 {
                self.framebuffer[row_dst + right_px * 4..row_dst + SCREEN_WIDTH * 4]
                    .copy_from_slice(&bg.rgba[row_src..row_src + sx * 4]);
            }
        }
    }

    fn blit_full_ui_bg(&mut self, bg_id: usize) {
        let bg = &self.assets.ui_screens[bg_id];
        let copy_len = self.framebuffer.len().min(bg.rgba.len());
        self.framebuffer[..copy_len].copy_from_slice(&bg.rgba[..copy_len]);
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

    fn draw_rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, thick: i32, r: u8, g: u8, b: u8) {
        self.fill_rect_alpha(x, y, w, thick, r, g, b, 255);
        self.fill_rect_alpha(x, y + h - thick, w, thick, r, g, b, 255);
        self.fill_rect_alpha(x, y, thick, h, r, g, b, 255);
        self.fill_rect_alpha(x + w - thick, y, thick, h, r, g, b, 255);
    }

    fn render_attract(&mut self) {
        match self.attract_phase {
            0 => self.render_attract_dragon_emblem(),
            1 => self.render_attract_clouds_title(),
            2 => self.render_attract_bio(),
            3 => self.render_attract_demo_fight(),
            4 => self.render_attract_wasteland_title(),
            _ => self.render_attract_streaks(),
        }
    }

    fn render_attract_prompt_footer(&mut self, prompt_y: i32, title_y: i32) {
        if ((self.frame_count / 22) & 1) == 0 {
            let prompt = if self.free_play {
                "FREE PLAY  -  PRESS START"
            } else if self.credits > 0 {
                "PRESS 1P OR 2P START"
            } else {
                "INSERT COIN"
            };
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 / 2,
                prompt_y,
                prompt,
                false,
                (255, 240, 120),
                (230, 140, 30),
            );
        }

        // Clean bottom banner: Year, company name, and copyright removed — replaced with the name of the game!
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            title_y,
            "MORTAL KOMBAT II",
            true,
            (255, 215, 70),
            (200, 48, 24),
        );

        if !self.free_play {
            let s = format!("CREDITS {}", self.credits);
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 / 2,
                242,
                &s,
                false,
                (220, 220, 235),
                (140, 150, 170),
            );
        }
    }

    fn render_attract_dragon_emblem(&mut self) {
        // Phase 0: Iconic crimson backdrop with pulsing golden MK2 dragon emblem
        for y in 0..SCREEN_HEIGHT {
            let t = y as f32 / SCREEN_HEIGHT as f32;
            let dist = (t - 0.48).abs() * 2.0;
            let r = (68.0 * (1.0 - dist * 0.65)).clamp(14.0, 72.0) as u8;
            let g = (8.0 * (1.0 - dist * 0.6)).clamp(2.0, 12.0) as u8;
            let b = (10.0 * (1.0 - dist * 0.5)).clamp(3.0, 14.0) as u8;
            let row = y * SCREEN_WIDTH * 4;
            for x in 0..SCREEN_WIDTH {
                let di = row + x * 4;
                self.framebuffer[di] = r;
                self.framebuffer[di + 1] = g;
                self.framebuffer[di + 2] = b;
                self.framebuffer[di + 3] = 255;
            }
        }

        // Pulsing warm golden ember glow behind the dragon medallion
        let pulse = (((self.state_timer as f32 * 0.09).sin() * 0.5 + 0.5) * 42.0) as u8;
        self.fill_rect_alpha(108, 22, 184, 174, 190, 60, 15, 24 + pulse);

        let big = &self.assets.ui_sprites[UI_BIG_DRAGON_EMBLEM];
        let bx = (SCREEN_WIDTH as i32 - big.width as i32) / 2;
        let by = (SCREEN_HEIGHT as i32 - big.height as i32) / 2 - 14;
        blit_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, big, bx, by);

        // Sweeping metallic glint across the emblem
        let glint_y = ((self.state_timer as i32 * 3) % (big.height as i32 + 60)) - 30;
        if glint_y >= 0 && glint_y < big.height as i32 {
            self.fill_rect_alpha(bx + 18, by + glint_y, big.width as i32 - 36, 5, 255, 235, 160, 48);
        }

        self.render_attract_prompt_footer(204, 224);
    }

    fn render_attract_clouds_title(&mut self) {
        // Phase 1: Drifting dark storm clouds + lightning + sweeping MORTAL KOMBAT II reveal
        let drift = (self.frame_count / 3) as usize;
        self.blit_scrolling_ui_bg(UI_BG_ATTRACT_CLOUDS, drift);

        // Dramatic lightning flashes & bolts across the night clouds
        let flash_phase = self.state_timer % 95;
        if flash_phase == 18 || flash_phase == 20 || flash_phase == 64 {
            self.fill_rect_alpha(0, 0, SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32, 175, 200, 255, 62);
            let bolt_x = if flash_phase == 64 { 295 } else { 88 };
            for seg in 0..9 {
                let sx = bolt_x + if (seg & 1) == 0 { -6 } else { 6 };
                self.fill_rect_alpha(sx, seg * 16, 3, 18, 230, 242, 255, 210);
            }
        }

        // Golden Dragon Medallion drifting subtly in the storm
        let med = &self.assets.ui_sprites[UI_DRAGON_MEDALLION];
        let mx = (SCREEN_WIDTH as i32 - med.width as i32) / 2;
        let bob = ((self.state_timer as f32 * 0.06).sin() * 3.0) as i32;
        blit_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, med, mx, 88 + bob);

        // Full MORTAL KOMBAT II Logo sliding in smoothly from top during first 28 frames
        let logo = &self.assets.ui_sprites[UI_LOGO_MK2_BANNER];
        let lx = (SCREEN_WIDTH as i32 - logo.width as i32) / 2;
        let slide = if self.state_timer < 28 {
            let t = 1.0 - (self.state_timer as f32 / 28.0);
            -(t * t * 72.0) as i32
        } else {
            0
        };
        blit_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, logo, lx, 12 + slide);

        // Sweeping golden highlight bar across the logo
        if self.state_timer >= 30 && self.state_timer < 110 {
            let sweep_x = lx + ((self.state_timer as i32 - 30) * (logo.width as i32 + 40)) / 80 - 20;
            self.fill_rect_alpha(sweep_x, 14, 18, logo.height as i32 - 4, 255, 240, 175, 55);
        }

        self.render_attract_prompt_footer(196, 222);
    }

    fn render_attract_bio(&mut self) {
        // Phase 2: Character Bio stone tablet with live animated fighter showcase
        let fid = self.attract_cycle % 12;
        let drift = (self.frame_count / 4) as usize;
        self.blit_scrolling_ui_bg(UI_BG_ATTRACT_CLOUDS, drift);
        self.fill_rect_alpha(0, 0, SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32, 8, 8, 16, 125);

        // Sculpted stone tablet frame
        self.fill_rect_alpha(18, 16, 364, 218, 22, 22, 30, 232);
        self.draw_rect_outline(18, 16, 364, 218, 2, 130, 125, 118);
        self.draw_rect_outline(21, 19, 358, 212, 1, 70, 68, 76);

        // Header: Fighter Name
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            24,
            FIGHTERS[fid].name,
            true,
            (255, 225, 80),
            (215, 75, 20),
        );

        // Left showcase panel with dark stone pedestal + live animated fighter
        self.fill_rect_alpha(30, 48, 116, 174, 14, 12, 20, 225);
        self.draw_rect_outline(30, 48, 116, 174, 1, 105, 96, 84);
        self.fill_rect_alpha(44, 200, 88, 8, 0, 0, 0, 140);

        // Alternate between fighting stance and a signature pose mid-bio!
        let slot = if self.state_timer >= 120 && self.state_timer < 172 {
            ANIM_VICTORY
        } else {
            ANIM_STANCE
        };
        let alen = get_anim_len(fid, slot);
        let step = if slot == ANIM_VICTORY {
            (((self.state_timer - 120) / 5) as usize).min(alen - 1)
        } else {
            ((self.frame_count / 6) as usize) % alen
        };
        let frame_id = get_anim_frame_id(fid, slot, step);
        let frame = self.assets.get_frame(frame_id).clone();
        blit_fighter_frame(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            &frame,
            fid,
            false,
            88,
            76,
            false,
            PaletteTint::Normal,
            255,
        );

        // Right panel: authentic MK2 character bio story text + special moves
        let bio = FIGHTER_BIOS[fid];
        for (i, line) in bio.iter().enumerate() {
            draw_mk_text(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                158,
                56 + i as i32 * 13,
                line,
                false,
                (238, 238, 248),
                (160, 168, 190),
            );
        }

        let spec_hdr = "SIGNATURE MOVES:";
        draw_mk_text(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            158,
            182,
            spec_hdr,
            false,
            (255, 220, 90),
            (205, 120, 30),
        );
        let moves = format!("{} / {}", FIGHTERS[fid].proj_name, FIGHTERS[fid].rush_name);
        draw_mk_text(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            158,
            196,
            &moves,
            false,
            (130, 245, 160),
            (45, 180, 75),
        );

        if ((self.frame_count / 24) & 1) == 0 {
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 / 2,
                240,
                if self.free_play { "FREE PLAY - PRESS START" } else { "INSERT COIN" },
                false,
                (255, 235, 120),
                (215, 130, 30),
            );
        }
    }

    fn render_attract_demo_fight(&mut self) {
        // Phase 3: Full live AI vs AI demo battle in an arena!
        self.render_arena_scene();
        if self.state_timer < 36 {
            let fban = &self.assets.ui_sprites[UI_BANNER_FIGHT];
            blit_rgba(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                fban,
                (SCREEN_WIDTH as i32 - fban.width as i32) / 2,
                84,
            );
        }
        if ((self.frame_count / 20) & 1) == 0 {
            let banner = if self.free_play {
                "FREE PLAY  -  PRESS START"
            } else {
                "INSERT COIN"
            };
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 / 2,
                240,
                banner,
                false,
                (255, 240, 120),
                (225, 120, 25),
            );
        }
    }

    fn render_attract_wasteland_title(&mut self) {
        // Phase 4: Slowly panning purple Wasteland sky + MORTAL KOMBAT II banner
        let st = &self.assets.stages[2 % NUM_STAGES];
        let max_cam = (st.width as i32 - SCREEN_WIDTH as i32).max(0);
        let pan = ((self.state_timer as f32 / ATTRACT_PHASE_DURATIONS[4] as f32) * max_cam as f32) as i32;
        let cam_x = pan.clamp(0, max_cam) as usize;
        for y in 0..SCREEN_HEIGHT {
            let src_start = (y * st.width + cam_x) * 4;
            let dst_start = y * SCREEN_WIDTH * 4;
            self.framebuffer[dst_start..dst_start + SCREEN_WIDTH * 4]
                .copy_from_slice(&st.rgba[src_start..src_start + SCREEN_WIDTH * 4]);
        }
        self.fill_rect_alpha(0, 0, SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32, 16, 4, 24, 72);

        let logo = &self.assets.ui_sprites[UI_LOGO_MK2_BANNER];
        let lx = (SCREEN_WIDTH as i32 - logo.width as i32) / 2;
        blit_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, logo, lx, 22);

        if ((self.frame_count / 20) & 1) == 0 {
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 / 2,
                148,
                if self.free_play { "FREE PLAY" } else { "INSERT COIN" },
                true,
                (255, 240, 120),
                (220, 110, 25),
            );
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 / 2,
                172,
                "PRESS 1P OR 2P START",
                false,
                (245, 245, 255),
                (170, 180, 210),
            );
        }

        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            222,
            "MORTAL KOMBAT II",
            true,
            (255, 215, 70),
            (200, 48, 24),
        );
    }

    fn render_attract_streaks(&mut self) {
        // Phase 5: Authentic MK2 "LONGEST WINNING STREAKS" stone leaderboard
        let drift = (self.frame_count / 5) as usize;
        self.blit_scrolling_ui_bg(UI_BG_ATTRACT_CLOUDS, drift);
        self.fill_rect_alpha(16, 10, 368, 234, 18, 18, 24, 236);
        self.draw_rect_outline(16, 10, 368, 234, 2, 120, 115, 110);

        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            18,
            "LONGEST WINNING STREAKS",
            true,
            (255, 225, 80),
            (215, 75, 20),
        );

        let default_rows: [(&str, &str, u32); 11] = [
            ("EJB", "LIU KANG", 15),
            ("JTV", "SUB-ZERO", 12),
            ("SAL", "SCORPION", 11),
            ("DAN", "RAIDEN", 10),
            ("TON", "KUNG LAO", 9),
            ("CAR", "KITANA", 8),
            ("JOS", "MILEENA", 7),
            ("MKT", "BARAKA", 6),
            ("JAX", "JAX", 5),
            ("REP", "REPTILE", 4),
            ("CGE", "JOHNNY CAGE", 3),
        ];

        let mut rows: Vec<(String, String, u32)> = default_rows
            .iter()
            .map(|(ini, f, w)| ((*ini).to_string(), (*f).to_string(), *w))
            .collect();
        if self.win_streak > 0 {
            let pf = FIGHTERS[self.fighters[0].fighter_id].name.to_string();
            rows.push(("YOU".to_string(), pf, self.win_streak));
            rows.sort_by(|a, b| b.2.cmp(&a.2));
            rows.truncate(11);
        }

        for (idx, (ini, fighter, wins)) in rows.iter().enumerate() {
            let y = 46 + idx as i32 * 16;
            let (top_c, bot_c) = if idx == 0 {
                ((95, 175, 255), (35, 95, 235)) // #1 Electric Blue
            } else if idx < 7 {
                ((255, 95, 75), (195, 25, 25)) // #2..7 Crimson Red
            } else {
                ((95, 255, 125), (30, 185, 55)) // #8..11 Emerald Green
            };

            let rank_str = format!("{:>2}. {}", idx + 1, ini);
            draw_mk_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 32, y, &rank_str, false, top_c, bot_c);
            draw_mk_text(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, 118, y, fighter, false, top_c, bot_c);
            let win_str = format!("{:>2} WINS IN A ROW", wins);
            let ww = crate::mk_ref::assets::measure_mk_text(&win_str, false);
            draw_mk_text(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                368 - ww,
                y,
                &win_str,
                false,
                top_c,
                bot_c,
            );
        }

        if ((self.frame_count / 24) & 1) == 0 {
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 / 2,
                228,
                if self.free_play { "FREE PLAY - PRESS START" } else { "INSERT COIN" },
                false,
                (255, 235, 120),
                (215, 130, 30),
            );
        }
    }

    fn render_char_select(&mut self) {
        self.blit_full_ui_bg(UI_BG_CHAR_SELECT);

        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            6,
            "CHOOSE YOUR FIGHTER",
            true,
            (255, 230, 95),
            (215, 110, 25),
        );

        // 4 x 3 Grid of 55x70 digitized portraits centered at x = 82..318, y = 28..244
        let cell_w = 57;
        let cell_h = 72;
        let start_x = (SCREEN_WIDTH as i32 - 4 * cell_w) / 2;
        let start_y = 26;

        for slot in 0..12 {
            let col = (slot % 4) as i32;
            let row = (slot / 4) as i32;
            let px = start_x + col * cell_w;
            let py = start_y + row * cell_h;
            let fid = SELECT_GRID[slot];
            let spr = &self.assets.ui_sprites[UI_PORTRAIT_FT_0 + fid];
            blit_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, spr, px + 1, py + 1);

            let is_p1 = self.p1_cursor == slot;
            let is_p2 = self.two_player && self.p2_cursor == slot;
            // Arcade-authentic darkened blue tint when a fighter is locked in
            if (is_p1 && self.p1_locked) || (is_p2 && self.p2_locked) {
                self.fill_rect_alpha(px + 1, py + 1, 55, 70, 12, 24, 68, 130);
            }
            if is_p1 {
                let flash = if self.p1_locked || ((self.frame_count / 6) & 1) == 0 {
                    (40, 255, 80)
                } else {
                    (180, 255, 180)
                };
                self.draw_rect_outline(px, py, 57, 72, 2, flash.0, flash.1, flash.2);
                draw_mk_text(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    px + 4,
                    py + 4,
                    "1P",
                    false,
                    (120, 255, 140),
                    (30, 190, 50),
                );
            }
            if is_p2 {
                let flash = if self.p2_locked || ((self.frame_count / 6) & 1) == 0 {
                    (255, 60, 60)
                } else {
                    (255, 180, 180)
                };
                let inset = if is_p1 { 2 } else { 0 };
                self.draw_rect_outline(
                    px + inset,
                    py + inset,
                    57 - inset * 2,
                    72 - inset * 2,
                    2,
                    flash.0,
                    flash.1,
                    flash.2,
                );
                draw_mk_text(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    px + 37,
                    py + 4,
                    "2P",
                    false,
                    (255, 130, 130),
                    (220, 30, 30),
                );
            }
        }

        // Live animated stance previews on left (P1) and right (P2) — plays Victory pose once locked!
        let p1_fid = SELECT_GRID[self.p1_cursor];
        let p1_slot = if self.p1_locked { ANIM_VICTORY } else { ANIM_STANCE };
        let p1_alen = get_anim_len(p1_fid, p1_slot);
        let p1_step = if self.p1_locked {
            (((self.state_timer.saturating_sub(1000)) / 5) as usize).min(p1_alen - 1)
        } else {
            ((self.frame_count / 7) as usize) % p1_alen
        };
        let p1_frame_id = get_anim_frame_id(p1_fid, p1_slot, p1_step);
        let p1_frame = self.assets.get_frame(p1_frame_id).clone();
        blit_fighter_frame(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            &p1_frame,
            p1_fid,
            false,
            42,
            106,
            false,
            PaletteTint::Normal,
            255,
        );
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            42,
            242,
            FIGHTERS[p1_fid].name,
            false,
            (120, 255, 140),
            (40, 180, 60),
        );

        if self.two_player {
            let p2_fid = SELECT_GRID[self.p2_cursor];
            let p2_slot = if self.p2_locked { ANIM_VICTORY } else { ANIM_STANCE };
            let p2_alen = get_anim_len(p2_fid, p2_slot);
            let p2_step = if self.p2_locked {
                (((self.state_timer.saturating_sub(1000)) / 5) as usize).min(p2_alen - 1)
            } else {
                ((self.frame_count / 7) as usize) % p2_alen
            };
            let p2_frame_id = get_anim_frame_id(p2_fid, p2_slot, p2_step);
            let p2_frame = self.assets.get_frame(p2_frame_id).clone();
            blit_fighter_frame(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                &p2_frame,
                p2_fid,
                p2_fid == p1_fid,
                SCREEN_WIDTH as i32 - 42,
                106,
                true,
                PaletteTint::Normal,
                255,
            );
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 - 42,
                242,
                FIGHTERS[p2_fid].name,
                false,
                (255, 140, 140),
                (210, 40, 40),
            );
        } else {
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 - 44,
                232,
                "2P PRESS",
                false,
                (230, 230, 240),
                (140, 150, 170),
            );
            draw_mk_text_centered(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                SCREEN_WIDTH as i32 - 44,
                242,
                "START",
                false,
                (255, 220, 90),
                (210, 120, 30),
            );
        }
    }

    fn render_battle_plan(&mut self) {
        // Authentic MK2 vertically scrolling Battle Plan Mountain Tower
        self.blit_full_ui_bg(UI_BG_BATTLE_PLAN);

        let cur_opp = self.ladder_order[self.ladder_pos];
        let p1_fid = SELECT_GRID[self.p1_cursor];

        // Smooth camera pan from Shao Kahn peak (top) down to the player's current rung
        let rung_h = 52i32;
        let top_kahn_y = 32i32;
        let first_rung_y = 148i32; // rung 13 (Shao Kahn / Kintaro top) down to rung 0
        let target_rung_world_y = first_rung_y + (13 - self.ladder_pos as i32) * rung_h;
        let target_scroll = (target_rung_world_y - 134).max(0) as f32;
        let t = (self.state_timer as f32 / 72.0).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t) * (1.0 - t);
        let scroll_y = (target_scroll * eased) as i32;

        // Dark rocky mountain pillar behind the tower rungs
        self.fill_rect_alpha(154, 0, 92, SCREEN_HEIGHT as i32, 18, 14, 24, 170);
        self.draw_rect_outline(154, 0, 92, SCREEN_HEIGHT as i32, 2, 68, 56, 82);

        // Shao Kahn statue at the summit of the tower
        let kahn = &self.assets.ui_sprites[UI_LADDER_KAHN_STATUE];
        let kahn_sy = top_kahn_y - scroll_y;
        if kahn_sy + kahn.height as i32 > 0 && kahn_sy < SCREEN_HEIGHT as i32 {
            blit_rgba(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                kahn,
                (SCREEN_WIDTH as i32 - kahn.width as i32) / 2,
                kahn_sy,
            );
        }

        // Draw all 14 tower rungs from summit (idx 13) down to base (idx 0)
        for rung in 0..14usize {
            let opp_id = self.ladder_order[rung];
            let world_y = first_rung_y + (13 - rung as i32) * rung_h;
            let sy = world_y - scroll_y;
            if sy < -54 || sy > SCREEN_HEIGHT as i32 + 10 {
                continue;
            }
            let icon_id = if opp_id < 12 {
                UI_LADDER_FT_0 + opp_id
            } else if opp_id == 12 {
                UI_LADDER_FT_12_KINTARO
            } else {
                UI_LADDER_QUESTION
            };
            let (iw, ih) = {
                let icon = &self.assets.ui_sprites[icon_id];
                (icon.width as i32, icon.height as i32)
            };
            let ix = (SCREEN_WIDTH as i32 - iw) / 2;

            // Stone block frame around each rung
            self.fill_rect_alpha(ix - 4, sy - 3, iw + 8, ih + 6, 30, 26, 38, 220);
            let icon = &self.assets.ui_sprites[icon_id];
            blit_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, icon, ix, sy);

            if rung < self.ladder_pos {
                // Defeated opponent dimmed
                self.fill_rect_alpha(ix, sy, iw, ih, 10, 8, 14, 155);
            } else if rung == self.ladder_pos {
                // Pulsing golden highlight around active opponent + P1 icon alongside!
                let border = if ((self.frame_count / 6) & 1) == 0 {
                    (255, 225, 70)
                } else {
                    (255, 110, 35)
                };
                self.draw_rect_outline(
                    ix - 4,
                    sy - 3,
                    iw + 8,
                    ih + 6,
                    2,
                    border.0,
                    border.1,
                    border.2,
                );
                let (p1w, p1h) = {
                    let p1_icon = &self.assets.ui_sprites[UI_LADDER_FT_0 + p1_fid];
                    (p1_icon.width as i32, p1_icon.height as i32)
                };
                let p1x = ix - p1w - 24;
                self.fill_rect_alpha(p1x - 3, sy - 3, p1w + 6, p1h + 6, 20, 40, 22, 220);
                self.draw_rect_outline(p1x - 3, sy - 3, p1w + 6, p1h + 6, 2, 70, 255, 100);
                let p1_icon = &self.assets.ui_sprites[UI_LADDER_FT_0 + p1_fid];
                blit_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, p1_icon, p1x, sy);
            }
        }

        // Top header bar
        self.fill_rect_alpha(0, 0, SCREEN_WIDTH as i32, 26, 12, 8, 20, 195);
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            6,
            "MORTAL KOMBAT BATTLE PLAN",
            true,
            (255, 225, 85),
            (205, 65, 20),
        );

        // Bottom match info footer
        self.fill_rect_alpha(0, 222, SCREEN_WIDTH as i32, 32, 10, 8, 18, 215);
        let match_str = format!(
            "MATCH {} OF 14  -  {} VS {}",
            self.ladder_pos + 1,
            FIGHTERS[p1_fid].name,
            FIGHTERS[cur_opp].name
        );
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            234,
            &match_str,
            false,
            (255, 235, 130),
            (210, 140, 40),
        );
    }

    fn render_arena_scene(&mut self) {
        let st = &self.assets.stages[self.stage_idx % NUM_STAGES];
        let shake_x = if self.shake_timer > 0 {
            ((self.frame_count as i32 * 7) % 5) - 2
        } else {
            0
        };
        let shake_y = if self.shake_timer > 0 {
            ((self.frame_count as i32 * 11) % 5) - 2
        } else {
            0
        };
        let cam_x = (self.camera_x as i32 + shake_x).clamp(0, (st.width as i32 - SCREEN_WIDTH as i32).max(0));

        // Copy visible 400x254 slice of the 560x254 arena
        for y in 0..SCREEN_HEIGHT {
            let sy = (y as i32 + shake_y).clamp(0, st.height as i32 - 1) as usize;
            let src_start = (sy * st.width + cam_x as usize) * 4;
            let dst_start = y * SCREEN_WIDTH * 4;
            self.framebuffer[dst_start..dst_start + SCREEN_WIDTH * 4]
                .copy_from_slice(&st.rgba[src_start..src_start + SCREEN_WIDTH * 4]);
        }

        // Darken sky during FINISH HIM / FATALITY
        if self.sky_darken > 0 {
            self.fill_rect_alpha(
                0,
                0,
                SCREEN_WIDTH as i32,
                SCREEN_HEIGHT as i32,
                18,
                4,
                8,
                self.sky_darken,
            );
        }

        // Ground shadows under both fighters
        for i in 0..2 {
            let sx = self.fighters[i].x as i32 - cam_x;
            let lift = (GROUND_Y - self.fighters[i].y).max(0.0);
            let sw = (48.0 - lift * 0.22).max(18.0) as i32;
            self.fill_rect_alpha(sx - sw / 2, GROUND_Y as i32 - 4, sw, 7, 0, 0, 0, 125);
        }

        // Draw fighters (attacker on top)
        let draw_order = if self.fighters[0].is_attacking() && !self.fighters[1].is_attacking() {
            [1, 0]
        } else {
            [0, 1]
        };

        for &idx in &draw_order {
            let f = &self.fighters[idx];
            let slot = f.anim_slot();
            let alen = get_anim_len(f.fighter_id, slot);
            let step = match f.action {
                Action::Idle | Action::WalkFwd | Action::WalkBack | Action::Dizzy => {
                    ((f.action_timer / 6) as usize) % alen
                }
                Action::Jump => ((f.action_timer / 5) as usize) % alen,
                _ => ((f.action_timer / 4) as usize).min(alen - 1),
            };
            let frame_id = get_anim_frame_id(f.fighter_id, slot, step);
            let fid = f.fighter_id;
            let use_p2 = f.use_p2_pal;
            let sx = f.x as i32 - cam_x;
            let sy = f.y as i32 - 134;
            let flip = !f.facing_right;
            let tint = if f.frozen_timer > 0 {
                PaletteTint::Frozen
            } else if f.hit_flash > 0 {
                PaletteTint::HitFlash
            } else if f.action == Action::SpecialRush && fid == 2 {
                PaletteTint::ShadowGreen
            } else if f.action == Action::SpecialRush && fid == 7 {
                PaletteTint::ShadowBlue
            } else if f.action == Action::Decapitated {
                PaletteTint::Charred
            } else {
                PaletteTint::Normal
            };
            let is_rush = f.action == Action::SpecialRush;

            let frame = self.assets.get_frame(frame_id).clone();

            // Shadow afterimage trail for Shadow Kick / Torpedo / Bicycle Kick
            if is_rush {
                let trail_dir = if flip { 1 } else { -1 };
                let trail_tint = if fid == 2 {
                    PaletteTint::ShadowGreen
                } else {
                    PaletteTint::ShadowBlue
                };
                blit_fighter_frame(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    &frame,
                    fid,
                    use_p2,
                    sx + trail_dir * 16,
                    sy,
                    flip,
                    trail_tint,
                    115,
                );
            }

            blit_fighter_frame(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                &frame,
                fid,
                use_p2,
                sx,
                sy,
                flip,
                tint,
                255,
            );
        }

        // Draw projectiles
        for i in 0..self.projectiles.len() {
            let p = self.projectiles[i].clone();
            let px = p.x as i32 - cam_x;
            let py = p.y as i32;
            // Rope line for Scorpion's Spear!
            if p.is_spear {
                let ox = p.origin_x as i32 - cam_x;
                let x0 = ox.min(px);
                let w = (ox - px).abs().max(1);
                self.fill_rect_alpha(x0, py, w, 2, 235, 200, 70, 255);
            }
            let alen = get_anim_len(p.fighter_id, ANIM_PROJECTILE);
            let step = ((p.timer / 3) as usize) % alen;
            let fid = get_anim_frame_id(p.fighter_id, ANIM_PROJECTILE, step);
            let frame = self.assets.get_frame(fid).clone();
            // Glowing aura behind projectile
            self.fill_rect_alpha(px - 12, py - 10, 24, 20, p.color.0, p.color.1, p.color.2, 95);
            blit_fighter_frame(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                &frame,
                p.fighter_id,
                false,
                px,
                py - 18,
                p.vx < 0.0,
                PaletteTint::Normal,
                255,
            );
        }

        // Draw blood / hit-spark particles
        for i in 0..self.particles.len() {
            let pt = &self.particles[i];
            let px = pt.x as i32 - cam_x;
            let py = pt.y as i32;
            self.fill_rect_alpha(px, py, pt.size, pt.size, pt.color.0, pt.color.1, pt.color.2, 255);
        }

        // Dan Forden "TOASTY!" easter egg sliding in from bottom-right!
        if self.toasty_timer > 0 {
            let dan = &self.assets.ui_sprites[UI_TOASTY_DAN];
            let slide = if self.toasty_timer > 82 {
                (self.toasty_timer - 82) as i32 * 8
            } else if self.toasty_timer < 14 {
                (14 - self.toasty_timer) as i32 * 8
            } else {
                0
            };
            let dx = SCREEN_WIDTH as i32 - dan.width as i32 + slide;
            let dy = SCREEN_HEIGHT as i32 - dan.height as i32;
            blit_rgba(&mut self.framebuffer, SCREEN_WIDTH, SCREEN_HEIGHT, dan, dx, dy);
        }

        // Authentic MK2 Top HUD
        self.render_hud();

        // Center Combat Banners
        match self.mode {
            GameMode::RoundIntro => {
                if self.state_timer < 66 {
                    let rtext = format!("ROUND {}", self.round_num);
                    draw_mk_text_centered(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        SCREEN_WIDTH as i32 / 2,
                        96,
                        &rtext,
                        true,
                        (255, 235, 95),
                        (215, 70, 20),
                    );
                    draw_mk_text_centered(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        SCREEN_WIDTH as i32 / 2,
                        118,
                        STAGES[self.stage_idx % NUM_STAGES].name,
                        false,
                        (230, 230, 240),
                        (140, 150, 170),
                    );
                } else {
                    let fban = &self.assets.ui_sprites[UI_BANNER_FIGHT];
                    blit_rgba(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        fban,
                        (SCREEN_WIDTH as i32 - fban.width as i32) / 2,
                        88,
                    );
                }
            }
            GameMode::FinishHim => {
                if ((self.frame_count / 6) & 1) == 0 {
                    let loser = 1 - self.winner_idx.unwrap_or(0);
                    let ban_id = if FIGHTERS[self.fighters[loser].fighter_id].is_female {
                        UI_BANNER_FINISH_HER
                    } else {
                        UI_BANNER_FINISH_HIM
                    };
                    let ban = &self.assets.ui_sprites[ban_id];
                    blit_rgba(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        ban,
                        (SCREEN_WIDTH as i32 - ban.width as i32) / 2,
                        78,
                    );
                }
                draw_mk_text_centered(
                    &mut self.framebuffer,
                    SCREEN_WIDTH,
                    SCREEN_HEIGHT,
                    SCREEN_WIDTH as i32 / 2,
                    124,
                    "DOWN+HP OR SPECIAL FOR FATALITY",
                    false,
                    (255, 190, 90),
                    (210, 50, 30),
                );
            }
            GameMode::FatalityAnim => {
                if self.state_timer >= 28 {
                    draw_mk_text_centered(
                        &mut self.framebuffer,
                        SCREEN_WIDTH,
                        SCREEN_HEIGHT,
                        SCREEN_WIDTH as i32 / 2,
                        84,
                        "FATALITY",
                        true,
                        (255, 70, 50),
                        (165, 10, 10),
                    );
                }
            }
            GameMode::RoundOver => {
                if self.state_timer >= 24 {
                    if let Some(w) = self.winner_idx {
                        let wname = format!("{} WINS", FIGHTERS[self.fighters[w].fighter_id].name);
                        draw_mk_text_centered(
                            &mut self.framebuffer,
                            SCREEN_WIDTH,
                            SCREEN_HEIGHT,
                            SCREEN_WIDTH as i32 / 2,
                            82,
                            &wname,
                            true,
                            (245, 248, 255),
                            (155, 165, 190),
                        );
                        if self.was_fatality {
                            draw_mk_text_centered(
                                &mut self.framebuffer,
                                SCREEN_WIDTH,
                                SCREEN_HEIGHT,
                                SCREEN_WIDTH as i32 / 2,
                                108,
                                "FATALITY",
                                true,
                                (255, 65, 50),
                                (165, 10, 10),
                            );
                        }
                        if self.was_flawless && self.state_timer >= 96 {
                            draw_mk_text_centered(
                                &mut self.framebuffer,
                                SCREEN_WIDTH,
                                SCREEN_HEIGHT,
                                SCREEN_WIDTH as i32 / 2,
                                132,
                                "FLAWLESS VICTORY",
                                false,
                                (255, 245, 160),
                                (230, 160, 40),
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn render_hud(&mut self) {
        let bar_y = 14;
        let bar_w = 158;
        let bar_h = 11;

        // P1 Life Bar (left: x = 16..174, drains right-to-left)
        self.fill_rect_alpha(15, bar_y - 1, bar_w + 2, bar_h + 2, 230, 195, 60, 255);
        self.fill_rect_alpha(16, bar_y, bar_w, bar_h, 130, 18, 18, 255);
        let p1_trail = ((self.fighters[0].trail_health / MAX_HEALTH as f32) * bar_w as f32) as i32;
        let p1_fill = ((self.fighters[0].health as f32 / MAX_HEALTH as f32) * bar_w as f32) as i32;
        if p1_trail > 0 {
            self.fill_rect_alpha(16, bar_y, p1_trail, bar_h, 225, 155, 30, 255);
        }
        if p1_fill > 0 {
            self.fill_rect_alpha(16, bar_y, p1_fill, bar_h, 28, 175, 48, 255);
            self.fill_rect_alpha(16, bar_y, p1_fill, 3, 120, 245, 110, 255);
        }
        draw_mk_text(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            20,
            bar_y + 2,
            FIGHTERS[self.fighters[0].fighter_id].name,
            false,
            (255, 245, 130),
            (235, 175, 40),
        );

        // P2 Life Bar (right: x = 226..384, drains left-to-right)
        let p2_x = SCREEN_WIDTH as i32 - 16 - bar_w;
        self.fill_rect_alpha(p2_x - 1, bar_y - 1, bar_w + 2, bar_h + 2, 230, 195, 60, 255);
        self.fill_rect_alpha(p2_x, bar_y, bar_w, bar_h, 130, 18, 18, 255);
        let p2_trail = ((self.fighters[1].trail_health / MAX_HEALTH as f32) * bar_w as f32) as i32;
        let p2_fill = ((self.fighters[1].health as f32 / MAX_HEALTH as f32) * bar_w as f32) as i32;
        if p2_trail > 0 {
            self.fill_rect_alpha(p2_x + (bar_w - p2_trail), bar_y, p2_trail, bar_h, 225, 155, 30, 255);
        }
        if p2_fill > 0 {
            self.fill_rect_alpha(p2_x + (bar_w - p2_fill), bar_y, p2_fill, bar_h, 28, 175, 48, 255);
            self.fill_rect_alpha(p2_x + (bar_w - p2_fill), bar_y, p2_fill, 3, 120, 245, 110, 255);
        }
        let p2_name = FIGHTERS[self.fighters[1].fighter_id].name;
        let p2_nw = crate::mk_ref::assets::measure_mk_text(p2_name, false);
        draw_mk_text(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            p2_x + bar_w - p2_nw - 4,
            bar_y + 2,
            p2_name,
            false,
            (255, 245, 130),
            (235, 175, 40),
        );

        // Dragon Win Medals (tucked cleanly under the inner ends of each life bar, matching arcade MK2)
        let medal = &self.assets.ui_sprites[UI_HUD_WIN_MEDAL];
        for m in 0..self.fighters[0].rounds_won.min(2) {
            blit_rgba(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                medal,
                156 - m as i32 * 17,
                bar_y + 13,
            );
        }
        for m in 0..self.fighters[1].rounds_won.min(2) {
            blit_rgba(
                &mut self.framebuffer,
                SCREEN_WIDTH,
                SCREEN_HEIGHT,
                medal,
                228 + m as i32 * 17,
                bar_y + 13,
            );
        }

        // Center 99-second Timer (authentic MK2 crimson-red digits)
        let secs = ((self.round_timer_frames + 59) / 60).clamp(0, 99);
        let tstr = format!("{:02}", secs);
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            10,
            &tstr,
            true,
            (255, 65, 45),
            (185, 18, 18),
        );

        // Authentic MK2 top-left WINS counter & top-right FREE PLAY / CREDITS
        let p1_wins = format!("{:02} WINS", self.win_streak.min(99));
        draw_mk_text(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            16,
            3,
            &p1_wins,
            false,
            (255, 235, 95),
            (215, 150, 25),
        );
        let right_hud = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CREDITS {}", self.credits)
        };
        let rw = crate::mk_ref::assets::measure_mk_text(&right_hud, false);
        draw_mk_text(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 - 16 - rw,
            3,
            &right_hud,
            false,
            (255, 235, 95),
            (215, 150, 25),
        );
    }

    fn render_continue_overlay(&mut self) {
        self.fill_rect_alpha(70, 74, 260, 108, 10, 6, 14, 220);
        self.draw_rect_outline(70, 74, 260, 108, 2, 220, 70, 40);
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            88,
            "CONTINUE?",
            true,
            (255, 225, 85),
            (220, 60, 25),
        );
        let cd = ((600 - self.state_timer.min(600)) / 60).min(9);
        let cds = format!("{}", cd);
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            116,
            &cds,
            true,
            (255, 255, 255),
            (180, 180, 210),
        );
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            152,
            if self.free_play { "FREE PLAY - PRESS START" } else { "INSERT COIN & PRESS START" },
            false,
            (150, 255, 160),
            (60, 190, 70),
        );
    }

    fn render_victory_ending(&mut self) {
        self.blit_full_ui_bg(UI_BG_ATTRACT_CLOUDS);
        let med = &self.assets.ui_sprites[UI_DRAGON_MEDALLION];
        blit_rgba(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            med,
            (SCREEN_WIDTH as i32 - med.width as i32) / 2,
            26,
        );
        let fid = self.fighters[0].fighter_id;
        let line = format!("{} IS SUPREME CHAMPION!", FIGHTERS[fid].name);
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            142,
            "MORTAL KOMBAT II CHAMPION",
            true,
            (255, 225, 80),
            (215, 70, 20),
        );
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            168,
            &line,
            false,
            (240, 245, 255),
            (165, 175, 205),
        );
        let sc = format!("FINAL SCORE: {:06}", self.score);
        draw_mk_text_centered(
            &mut self.framebuffer,
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            SCREEN_WIDTH as i32 / 2,
            194,
            &sc,
            false,
            (140, 255, 160),
            (50, 190, 75),
        );
    }
}

fn attack_spec(act: Action) -> AttackSpec {
    match act {
        Action::HiPunch => AttackSpec {
            damage: 10, range_x: 56.0, range_y: 42.0, startup: 3, active: 5, total: 12,
            knockback_x: 3.0, launch_vy: 0.0,
            is_low: false, is_heavy: false, is_uppercut: false, is_sweep: false,
        },
        Action::LoPunch => AttackSpec {
            damage: 9, range_x: 54.0, range_y: 44.0, startup: 3, active: 5, total: 12,
            knockback_x: 2.6, launch_vy: 0.0,
            is_low: false, is_heavy: false, is_uppercut: false, is_sweep: false,
        },
        Action::Uppercut => AttackSpec {
            damage: 28, range_x: 64.0, range_y: 66.0, startup: 5, active: 7, total: 24,
            knockback_x: 6.2, launch_vy: -10.5,
            is_low: false, is_heavy: true, is_uppercut: true, is_sweep: false,
        },
        Action::HiKick => AttackSpec {
            damage: 16, range_x: 66.0, range_y: 48.0, startup: 5, active: 6, total: 18,
            knockback_x: 4.5, launch_vy: 0.0,
            is_low: false, is_heavy: true, is_uppercut: false, is_sweep: false,
        },
        Action::LoKick => AttackSpec {
            damage: 13, range_x: 62.0, range_y: 48.0, startup: 4, active: 6, total: 16,
            knockback_x: 3.4, launch_vy: 0.0,
            is_low: false, is_heavy: false, is_uppercut: false, is_sweep: false,
        },
        Action::CrouchKick => AttackSpec {
            damage: 11, range_x: 58.0, range_y: 42.0, startup: 4, active: 5, total: 15,
            knockback_x: 2.8, launch_vy: 0.0,
            is_low: true, is_heavy: false, is_uppercut: false, is_sweep: false,
        },
        Action::Sweep => AttackSpec {
            damage: 15, range_x: 72.0, range_y: 44.0, startup: 6, active: 7, total: 22,
            knockback_x: 3.2, launch_vy: 0.0,
            is_low: true, is_heavy: true, is_uppercut: false, is_sweep: true,
        },
        Action::Roundhouse => AttackSpec {
            damage: 22, range_x: 70.0, range_y: 52.0, startup: 6, active: 7, total: 22,
            knockback_x: 7.4, launch_vy: -5.8,
            is_low: false, is_heavy: true, is_uppercut: false, is_sweep: false,
        },
        Action::JumpPunch => AttackSpec {
            damage: 14, range_x: 58.0, range_y: 56.0, startup: 3, active: 10, total: 18,
            knockback_x: 3.5, launch_vy: 0.0,
            is_low: false, is_heavy: false, is_uppercut: false, is_sweep: false,
        },
        Action::JumpKick => AttackSpec {
            damage: 18, range_x: 66.0, range_y: 58.0, startup: 3, active: 12, total: 20,
            knockback_x: 5.5, launch_vy: -4.2,
            is_low: false, is_heavy: true, is_uppercut: false, is_sweep: false,
        },
        Action::SpecialProj => AttackSpec {
            damage: 18, range_x: 0.0, range_y: 0.0, startup: 7, active: 2, total: 22,
            knockback_x: 4.0, launch_vy: 0.0,
            is_low: false, is_heavy: true, is_uppercut: false, is_sweep: false,
        },
        Action::SpecialRush => AttackSpec {
            damage: 22, range_x: 68.0, range_y: 56.0, startup: 4, active: 14, total: 26,
            knockback_x: 6.4, launch_vy: -5.2,
            is_low: false, is_heavy: true, is_uppercut: false, is_sweep: false,
        },
        _ => AttackSpec {
            damage: 0, range_x: 0.0, range_y: 0.0, startup: 0, active: 0, total: 1,
            knockback_x: 0.0, launch_vy: 0.0,
            is_low: false, is_heavy: false, is_uppercut: false, is_sweep: false,
        },
    }
}
