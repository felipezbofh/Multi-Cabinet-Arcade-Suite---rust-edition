#![allow(dead_code, unused_imports, clippy::all)]
//! Complete native Rust clone of Namco Pac-Man (1980).
//! Implements 224x288 arcade graphics, authentic ROM maze & palettes, smooth cornering,
//! Blinky/Pinky/Inky/Clyde target AI with Cruise Elroy & red-zone rules, level-accurate
//! speed/fright/scatter-chase tables, bonus fruits, 1P/2P alternating play, and all 3 intermissions.

use crate::pacman_ref::assets::{
    char_to_tile, BG_TILES, FRUIT_SPECS, MASTER_PALETTE, MAZE_DOTS, MAZE_TILES, PALETTE_TABLE,
    PAL_BLINKY, PAL_CLYDE, PAL_EYES, PAL_FRIGHT_BLUE, PAL_FRIGHT_WHITE, PAL_GHOST_DOOR,
    PAL_GHOST_SCORE, PAL_GIANT_PACMAN, PAL_INKY, PAL_MAZE_BLUE, PAL_MAZE_WHITE, PAL_PACMAN,
    PAL_PINKY,
    PAL_TEXT_CYAN, PAL_TEXT_ORANGE, PAL_TEXT_PEACH, PAL_TEXT_PINK, PAL_TEXT_RED, PAL_TEXT_WHITE,
    PAL_TEXT_YELLOW, SPRITES, SPR_GHOST_DOWN_0, SPR_GHOST_DOWN_1, SPR_GHOST_FRIGHT_0,
    SPR_GHOST_FRIGHT_1, SPR_GHOST_LEFT_0, SPR_GHOST_LEFT_1, SPR_GHOST_NAKED_0,
    SPR_GHOST_NAKED_1, SPR_GHOST_PATCHED_0, SPR_GHOST_PATCHED_1, SPR_GHOST_RIGHT_0,
    SPR_GHOST_RIGHT_1, SPR_GHOST_SNAG_0, SPR_GHOST_SNAG_1, SPR_GHOST_TORN_0, SPR_GHOST_TORN_1,
    SPR_GHOST_UP_0, SPR_GHOST_UP_1, SPR_GIANT_PAC_CLOSED, SPR_GIANT_PAC_HALF, SPR_GIANT_PAC_WIDE,
    SPR_NAIL_SNAG, SPR_PAC_CLOSED, SPR_PAC_DEATH_FRAMES, SPR_PAC_HALF_HORIZ, SPR_PAC_HALF_VERT,
    SPR_PAC_WIDE_HORIZ, SPR_PAC_WIDE_VERT, SPR_SCORE_1600, SPR_SCORE_200, SPR_SCORE_400,
    SPR_SCORE_800,
};
use crate::pacman_ref::audio::{MusicKind, PacmanAudio, SfxKind, SirenMode};

pub const SCREEN_WIDTH: usize = 224;
pub const SCREEN_HEIGHT: usize = 288;

const MAZE_TOP_ROW: i32 = 3;
const MAZE_ROWS: usize = 31;
const MAZE_COLS: usize = 28;
const TOTAL_DOTS: u16 = 244;

const PAC_START_X: f32 = 112.0;
const PAC_START_Y: f32 = 212.0; // row 26 center
const BLINKY_START_X: f32 = 112.0;
const BLINKY_START_Y: f32 = 116.0; // row 14 center
const HOUSE_DOOR_Y: f32 = 116.0; // row 14 center
const HOUSE_INTERIOR_Y: f32 = 140.0; // row 17 center
const FRUIT_X: f32 = 112.0;
const FRUIT_Y: f32 = 164.0; // row 20 center

const BASE_PX_PER_FRAME: f32 = 80.0 / 60.0; // 1.3333 px/frame at 100%

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub start1: bool,
    pub start2: bool,
    pub coin1: bool,
    pub coin2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Left,
    Down,
    Right,
}

impl Dir {
    #[inline]
    pub fn delta(self) -> (i32, i32) {
        match self {
            Self::Up => (0, -1),
            Self::Left => (-1, 0),
            Self::Down => (0, 1),
            Self::Right => (1, 0),
        }
    }

    #[inline]
    pub fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Left => Self::Right,
            Self::Down => Self::Up,
            Self::Right => Self::Left,
        }
    }

    #[inline]
    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Attract,
    StartIntro,
    Ready,
    Playing,
    EatGhostPause,
    PlayerDeath,
    LevelClear,
    Intermission,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GhostId {
    Blinky = 0,
    Pinky = 1,
    Inky = 2,
    Clyde = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GhostMode {
    InHouse,
    ExitingHouse,
    Normal,
    Frightened,
    Eaten,
    EnteringHouse,
}

#[derive(Clone, Debug)]
pub struct Ghost {
    pub id: GhostId,
    pub x: f32,
    pub y: f32,
    pub dir: Dir,
    pub mode: GhostMode,
    pub last_tile: (i32, i32),
    pub reverse_pending: bool,
    pub home_x: f32,
    pub bounce_dir: f32,
    pub personal_dots: u16,
    pub frightened_timer: u16,
    pub eaten_this_pellet: bool,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct LevelSpec {
    pub fruit_idx: usize,
    pub pac_speed: f32,
    pub pac_fright_speed: f32,
    pub ghost_speed: f32,
    pub ghost_tunnel_speed: f32,
    pub ghost_fright_speed: f32,
    pub elroy1_dots: u16,
    pub elroy1_speed: f32,
    pub elroy2_dots: u16,
    pub elroy2_speed: f32,
    pub fright_frames: u16,
    pub fright_flashes: u8,
    pub scatter_chase_frames: [u16; 7],
}

/// Returns authentic Namco Pac-Man specification for 1-based stage number.
pub fn level_spec(stage: u16) -> LevelSpec {
    let fruit_idx = match stage {
        1 => 0,
        2 => 1,
        3 | 4 => 2,
        5 | 6 => 3,
        7 | 8 => 4,
        9 | 10 => 5,
        11 | 12 => 6,
        _ => 7,
    };

    let fright_secs: u16 = match stage {
        1 => 6,
        2 => 5,
        3 => 4,
        4 => 3,
        5 => 2,
        6 => 5,
        7 | 8 => 2,
        9 => 1,
        10 => 5,
        11 => 2,
        12 | 13 => 1,
        14 => 3,
        15 | 16 => 1,
        17 => 0,
        18 => 1,
        _ => 0,
    };

    let fright_flashes: u8 = match stage {
        1..=8 | 10 | 11 | 14 => 5,
        9 | 12 | 13 | 15 | 16 | 18 => 3,
        _ => 0,
    };

    let elroy1_dots: u16 = match stage {
        1 => 20,
        2 => 30,
        3..=5 => 40,
        6..=8 => 50,
        9..=11 => 60,
        12..=14 => 80,
        15..=18 => 100,
        _ => 120,
    };
    let elroy2_dots = elroy1_dots / 2;

    let scatter_chase_frames = if stage == 1 {
        [420, 1200, 420, 1200, 300, 1200, 300]
    } else if stage <= 4 {
        [420, 1200, 420, 1200, 300, 61980, 1]
    } else {
        [300, 1200, 300, 1200, 300, 62220, 1]
    };

    let (pac_speed, pac_fright_speed, ghost_speed, ghost_tunnel_speed, ghost_fright_speed, elroy1_speed, elroy2_speed) =
        match stage {
            1 => (0.80, 0.90, 0.75, 0.40, 0.50, 0.80, 0.85),
            2..=4 => (0.90, 0.95, 0.85, 0.45, 0.55, 0.90, 0.95),
            5..=20 => (1.00, 1.00, 0.95, 0.50, 0.60, 1.00, 1.05),
            _ => (0.90, 0.90, 0.95, 0.50, 0.60, 1.00, 1.05),
        };

    LevelSpec {
        fruit_idx,
        pac_speed,
        pac_fright_speed,
        ghost_speed,
        ghost_tunnel_speed,
        ghost_fright_speed,
        elroy1_dots,
        elroy1_speed,
        elroy2_dots,
        elroy2_speed,
        fright_frames: fright_secs * 60,
        fright_flashes,
        scatter_chase_frames,
    }
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub score: u32,
    pub lives: u8,
    pub extra_life_awarded: bool,
    pub stage: u16,
    pub dots: [[u8; MAZE_COLS]; MAZE_ROWS],
    pub dots_eaten: u16,
    pub dots_remaining: u16,
    pub global_dot_counter_active: bool,
    pub global_dot_counter: u16,
    pub fruit_spawned_70: bool,
    pub fruit_spawned_170: bool,
}

impl PlayerState {
    fn new(starting_lives: u8) -> Self {
        Self {
            score: 0,
            lives: starting_lives,
            extra_life_awarded: false,
            stage: 1,
            dots: MAZE_DOTS,
            dots_eaten: 0,
            dots_remaining: TOTAL_DOTS,
            global_dot_counter_active: false,
            global_dot_counter: 0,
            fruit_spawned_70: false,
            fruit_spawned_170: false,
        }
    }

    fn reset_maze_for_next_stage(&mut self) {
        self.dots = MAZE_DOTS;
        self.dots_eaten = 0;
        self.dots_remaining = TOTAL_DOTS;
        self.global_dot_counter_active = false;
        self.global_dot_counter = 0;
        self.fruit_spawned_70 = false;
        self.fruit_spawned_170 = false;
    }
}

#[derive(Clone, Debug)]
pub struct FruitPopup {
    pub points: u32,
    pub timer: u16,
}

#[derive(Clone, Debug)]
pub struct GhostScorePopup {
    pub x: f32,
    pub y: f32,
    pub sprite_idx: usize,
    pub timer: u16,
}

pub struct PacmanGame {
    pub mode: GameMode,
    pub free_play: bool,
    pub credits: u8,
    pub two_player_game: bool,
    pub active_player: usize,
    pub players: [PlayerState; 2],
    pub high_score: u32,

    pub pac_x: f32,
    pub pac_y: f32,
    pub pac_dir: Dir,
    pub pac_desired_dir: Option<Dir>,
    pub pac_desired_ttl: u8,
    pub pac_anim_tick: u16,
    pub pac_pause_frames: u16,
    pub pac_visible: bool,
    pub pac_mouth_moving: bool,

    pub ghosts: [Ghost; 4],
    pub wave_idx: usize,
    pub wave_timer: u16,
    pub global_chase: bool,
    pub pellet_combo: u8,
    pub waka_toggle: bool,
    pub dot_inactivity_timer: u16,

    pub fruit_active: bool,
    pub fruit_timer: u16,
    pub fruit_popup: Option<FruitPopup>,
    pub ghost_popup: Option<GhostScorePopup>,
    pub eaten_ghost_idx: Option<usize>,

    pub frame_count: u64,
    pub state_timer: u16,
    pub attract_phase: u8,
    pub attract_timer: u16,
    pub intermission_act: u8,
    pub intermission_timer: u16,
    pub death_frame: usize,

    prev_inputs: GameInputs,
    rng_state: u32,

    pub audio: PacmanAudio,
    pub audio_samples: Vec<f32>,
    pub framebuffer: Vec<u8>,
}

impl PacmanGame {
    pub fn new(free_play: bool) -> Self {
        let mut game = Self {
            mode: GameMode::Attract,
            free_play,
            credits: 0,
            two_player_game: false,
            active_player: 0,
            players: [PlayerState::new(3), PlayerState::new(3)],
            high_score: 0,

            pac_x: PAC_START_X,
            pac_y: PAC_START_Y,
            pac_dir: Dir::Left,
            pac_desired_dir: None,
            pac_desired_ttl: 0,
            pac_anim_tick: 0,
            pac_pause_frames: 0,
            pac_visible: true,
            pac_mouth_moving: false,

            ghosts: Self::default_ghosts(),
            wave_idx: 0,
            wave_timer: 0,
            global_chase: false,
            pellet_combo: 0,
            waka_toggle: false,
            dot_inactivity_timer: 0,

            fruit_active: false,
            fruit_timer: 0,
            fruit_popup: None,
            ghost_popup: None,
            eaten_ghost_idx: None,

            frame_count: 0,
            state_timer: 0,
            attract_phase: 0,
            attract_timer: 0,
            intermission_act: 1,
            intermission_timer: 0,
            death_frame: 0,

            prev_inputs: GameInputs::default(),
            rng_state: 0x1980_0522,

            audio: PacmanAudio::new(),
            audio_samples: Vec::with_capacity(crate::pacman_ref::audio::SAMPLES_PER_FRAME),
            framebuffer: vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
        };
        game.render();
        game
    }

    fn default_ghosts() -> [Ghost; 4] {
        [
            Ghost {
                id: GhostId::Blinky,
                x: BLINKY_START_X,
                y: BLINKY_START_Y,
                dir: Dir::Left,
                mode: GhostMode::Normal,
                last_tile: (13, 14),
                reverse_pending: false,
                home_x: 112.0,
                bounce_dir: -1.0,
                personal_dots: 0,
                frightened_timer: 0,
                eaten_this_pellet: false,
                visible: true,
            },
            Ghost {
                id: GhostId::Pinky,
                x: 112.0,
                y: HOUSE_INTERIOR_Y,
                dir: Dir::Down,
                mode: GhostMode::InHouse,
                last_tile: (14, 17),
                reverse_pending: false,
                home_x: 112.0,
                bounce_dir: 1.0,
                personal_dots: 0,
                frightened_timer: 0,
                eaten_this_pellet: false,
                visible: true,
            },
            Ghost {
                id: GhostId::Inky,
                x: 96.0,
                y: HOUSE_INTERIOR_Y,
                dir: Dir::Up,
                mode: GhostMode::InHouse,
                last_tile: (12, 17),
                reverse_pending: false,
                home_x: 96.0,
                bounce_dir: -1.0,
                personal_dots: 0,
                frightened_timer: 0,
                eaten_this_pellet: false,
                visible: true,
            },
            Ghost {
                id: GhostId::Clyde,
                x: 128.0,
                y: HOUSE_INTERIOR_Y,
                dir: Dir::Up,
                mode: GhostMode::InHouse,
                last_tile: (16, 17),
                reverse_pending: false,
                home_x: 128.0,
                bounce_dir: -1.0,
                personal_dots: 0,
                frightened_timer: 0,
                eaten_this_pellet: false,
                visible: true,
            },
        ]
    }

    pub fn cur_player(&self) -> &PlayerState {
        &self.players[self.active_player]
    }

    pub fn cur_player_mut(&mut self) -> &mut PlayerState {
        &mut self.players[self.active_player]
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.attract_phase = 0;
        self.attract_timer = 0;
        self.two_player_game = false;
        self.active_player = 0;
        self.players = [PlayerState::new(3), PlayerState::new(3)];
        self.audio.stop_all();
        self.reset_positions(false);
        self.render();
    }

    pub fn start_new_game(&mut self, two_player: bool) {
        self.two_player_game = two_player;
        self.active_player = 0;
        self.players = [PlayerState::new(3), PlayerState::new(3)];
        self.audio.stop_all();
        self.reset_positions(false);
        self.mode = GameMode::StartIntro;
        self.state_timer = 252; // ~4.2s matching IntroTheme
        self.pac_visible = false;
        for g in &mut self.ghosts {
            g.visible = false;
        }
        self.audio.play_music(MusicKind::IntroTheme);
    }

    fn reset_positions(&mut self, keep_personal_dots: bool) {
        let prev_dots = [
            self.ghosts[1].personal_dots,
            self.ghosts[2].personal_dots,
            self.ghosts[3].personal_dots,
        ];
        self.pac_x = PAC_START_X;
        self.pac_y = PAC_START_Y;
        self.pac_dir = Dir::Left;
        self.pac_desired_dir = None;
        self.pac_desired_ttl = 0;
        self.pac_anim_tick = 0;
        self.pac_pause_frames = 0;
        self.pac_visible = true;
        self.pac_mouth_moving = false;

        self.ghosts = Self::default_ghosts();
        if keep_personal_dots {
            self.ghosts[1].personal_dots = prev_dots[0];
            self.ghosts[2].personal_dots = prev_dots[1];
            self.ghosts[3].personal_dots = prev_dots[2];
        }
        self.wave_idx = 0;
        self.wave_timer = 0;
        self.global_chase = false;
        self.pellet_combo = 0;
        self.dot_inactivity_timer = 0;
        self.fruit_active = false;
        self.fruit_timer = 0;
        self.fruit_popup = None;
        self.ghost_popup = None;
        self.eaten_ghost_idx = None;
    }

    #[inline]
    pub fn is_walkable(col: i32, row: i32) -> bool {
        if row == 17 && !(0..MAZE_COLS as i32).contains(&col) {
            return true; // Warp tunnel wraps around
        }
        if !(MAZE_TOP_ROW..MAZE_TOP_ROW + MAZE_ROWS as i32).contains(&row)
            || !(0..MAZE_COLS as i32).contains(&col)
        {
            return false;
        }
        MAZE_TILES[(row - MAZE_TOP_ROW) as usize][col as usize] == 0x40
    }

    #[inline]
    fn is_ghost_walkable(col: i32, row: i32, mode: GhostMode) -> bool {
        if Self::is_walkable(col, row) {
            return true;
        }
        // Ghost house door (cols 13..=14, row 15) & house interior (cols 11..=16, rows 16..=18)
        if matches!(mode, GhostMode::ExitingHouse | GhostMode::EnteringHouse) {
            if row == 15 && (col == 13 || col == 14) {
                return true;
            }
            if (16..=18).contains(&row) && (11..=16).contains(&col) {
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn screen_to_tile(x: f32, y: f32) -> (i32, i32) {
        let col = (x / 8.0).floor() as i32;
        let row = (y / 8.0).floor() as i32;
        (col, row)
    }

    #[inline]
    pub fn tile_center(col: i32, row: i32) -> (f32, f32) {
        (col as f32 * 8.0 + 4.0, row as f32 * 8.0 + 4.0)
    }

    fn next_rng(&mut self) -> u32 {
        self.rng_state ^= self.rng_state << 13;
        self.rng_state ^= self.rng_state >> 17;
        self.rng_state ^= self.rng_state << 5;
        self.rng_state
    }

    pub fn add_score(&mut self, pts: u32) {
        let p = &mut self.players[self.active_player];
        p.score = p.score.saturating_add(pts);
        if p.score >= 10_000 && !p.extra_life_awarded {
            p.extra_life_awarded = true;
            p.lives = p.lives.saturating_add(1);
            self.audio.play_sfx(SfxKind::ExtraLife);
        }
        if p.score > self.high_score {
            self.high_score = p.score;
        }
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin_edge = (inputs.coin1 && !self.prev_inputs.coin1)
            || (inputs.coin2 && !self.prev_inputs.coin2);
        let start1_edge = inputs.start1 && !self.prev_inputs.start1;
        let start2_edge = inputs.start2 && !self.prev_inputs.start2;

        if coin_edge && !self.free_play && self.credits < 99 {
            self.credits += 1;
            self.audio.play_sfx(SfxKind::Coin);
            if self.mode == GameMode::Attract && self.attract_phase != 2 {
                self.attract_phase = 2;
                self.attract_timer = 0;
            }
        }

        if self.mode == GameMode::Attract {
            if start1_edge {
                if self.free_play || self.credits >= 1 {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.start_new_game(false);
                }
            } else if start2_edge && (self.free_play || self.credits >= 2) {
                if !self.free_play {
                    self.credits -= 2;
                }
                self.start_new_game(true);
            }
        }

        match self.mode {
            GameMode::Attract => self.step_attract(),
            GameMode::StartIntro => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                }
                if self.state_timer == 120 {
                    // Show Pac-Man & ghosts in position, consume first life icon if 1UP ready
                    self.pac_visible = true;
                    for g in &mut self.ghosts {
                        g.visible = true;
                    }
                }
                if self.state_timer == 0 {
                    self.mode = GameMode::Playing;
                }
            }
            GameMode::Ready => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                }
                if self.state_timer == 0 {
                    self.mode = GameMode::Playing;
                }
            }
            GameMode::Playing => {
                let (up, down, left, right) = if self.two_player_game && self.active_player == 1 {
                    (
                        inputs.up || inputs.p2_up,
                        inputs.down || inputs.p2_down,
                        inputs.left || inputs.p2_left,
                        inputs.right || inputs.p2_right,
                    )
                } else {
                    (inputs.up, inputs.down, inputs.left, inputs.right)
                };
                self.step_playing(up, down, left, right);
            }
            GameMode::EatGhostPause => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                }
                if self.state_timer == 0 {
                    self.pac_visible = true;
                    if let Some(gi) = self.eaten_ghost_idx {
                        self.ghosts[gi].visible = true;
                    }
                    self.eaten_ghost_idx = None;
                    self.ghost_popup = None;
                    self.mode = GameMode::Playing;
                }
            }
            GameMode::PlayerDeath => {
                self.audio.set_siren(SirenMode::Off);
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                }
                // Wait ~50 frames freeze, then play 11 death frames (~6 frames each)
                let elapsed = 140u16.saturating_sub(self.state_timer);
                if elapsed == 30 {
                    for g in &mut self.ghosts {
                        g.visible = false;
                    }
                    self.audio.play_sfx(SfxKind::Death);
                }
                if elapsed >= 30 {
                    let df = ((elapsed - 30) / 8) as usize;
                    if df < SPR_PAC_DEATH_FRAMES.len() {
                        self.death_frame = df;
                        self.pac_visible = true;
                    } else {
                        self.pac_visible = false;
                    }
                }
                if self.state_timer == 0 {
                    self.finish_player_death();
                }
            }
            GameMode::LevelClear => {
                self.audio.set_siren(SirenMode::Off);
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                }
                if self.state_timer == 110 {
                    for g in &mut self.ghosts {
                        g.visible = false;
                    }
                }
                if self.state_timer == 0 {
                    self.advance_to_next_stage();
                }
            }
            GameMode::Intermission => {
                self.step_intermission();
            }
            GameMode::GameOver => {
                self.audio.set_siren(SirenMode::Off);
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                }
                if self.state_timer == 0 {
                    if self.two_player_game {
                        let other = 1 - self.active_player;
                        if self.players[other].lives > 0 {
                            self.active_player = other;
                            self.begin_ready_state(false);
                        } else {
                            self.reset();
                        }
                    } else {
                        self.reset();
                    }
                }
            }
        }

        // Update transient fruit popup
        if let Some(fp) = &mut self.fruit_popup {
            if fp.timer > 0 {
                fp.timer -= 1;
            }
            if fp.timer == 0 {
                self.fruit_popup = None;
            }
        }

        self.audio.step_frame_audio(&mut self.audio_samples);
        self.prev_inputs = inputs;
        self.render();
    }

    fn step_attract(&mut self) {
        self.audio.set_siren(SirenMode::Off);
        self.attract_timer = self.attract_timer.wrapping_add(1);
        if self.attract_phase == 0 && self.attract_timer >= 660 {
            self.attract_phase = 1;
            self.attract_timer = 0;
            self.players[0].reset_maze_for_next_stage();
            self.reset_positions(false);
        } else if self.attract_phase == 1 {
            // Live AI attract demo in the maze!
            let (up, down, left, right) = self.compute_demo_ai_inputs();
            self.step_playing_internal(up, down, left, right, true);
            if self.attract_timer >= 720 || self.mode != GameMode::Attract {
                self.mode = GameMode::Attract;
                self.attract_phase = 0;
                self.attract_timer = 0;
                self.players[0].reset_maze_for_next_stage();
                self.reset_positions(false);
            }
        } else if self.attract_phase == 2 && self.attract_timer >= 900 {
            self.attract_phase = 0;
            self.attract_timer = 0;
        }
    }

    fn compute_demo_ai_inputs(&self) -> (bool, bool, bool, bool) {
        let (col, row) = Self::screen_to_tile(self.pac_x, self.pac_y);
        let mut best_dir = self.pac_dir;
        let mut best_score = i32::MIN;
        for d in [Dir::Up, Dir::Left, Dir::Down, Dir::Right] {
            if d == self.pac_dir.opposite() {
                continue;
            }
            let (dx, dy) = d.delta();
            let nc = col + dx;
            let nr = row + dy;
            if !Self::is_walkable(nc, nr) {
                continue;
            }
            let mut s = ((self.frame_count as i32 + nc * 7 + nr * 13) % 5) - 2;
            if (MAZE_TOP_ROW..MAZE_TOP_ROW + MAZE_ROWS as i32).contains(&nr)
                && (0..MAZE_COLS as i32).contains(&nc)
                && self.players[0].dots[(nr - MAZE_TOP_ROW) as usize][nc as usize] > 0
            {
                s += 30;
            }
            // Avoid nearby normal ghosts
            for g in &self.ghosts {
                let (gc, gr) = Self::screen_to_tile(g.x, g.y);
                let dist = (gc - nc).abs() + (gr - nr).abs();
                if g.mode == GhostMode::Normal && dist <= 4 {
                    s -= (5 - dist) * 25;
                } else if g.mode == GhostMode::Frightened && dist <= 6 {
                    s += (7 - dist) * 20;
                }
            }
            if s > best_score {
                best_score = s;
                best_dir = d;
            }
        }
        (
            best_dir == Dir::Up,
            best_dir == Dir::Down,
            best_dir == Dir::Left,
            best_dir == Dir::Right,
        )
    }

    fn begin_ready_state(&mut self, keep_personal_dots: bool) {
        self.reset_positions(keep_personal_dots);
        self.mode = GameMode::Ready;
        self.state_timer = 110;
    }

    fn finish_player_death(&mut self) {
        self.players[self.active_player].lives =
            self.players[self.active_player].lives.saturating_sub(1);

        if self.players[self.active_player].lives == 0 {
            self.mode = GameMode::GameOver;
            self.state_timer = 150;
            return;
        }

        if self.two_player_game {
            let other = 1 - self.active_player;
            if self.players[other].lives > 0 {
                self.active_player = other;
            }
        }

        // Enable global dot counter after losing a life
        self.players[self.active_player].global_dot_counter_active = true;
        self.players[self.active_player].global_dot_counter = 0;
        self.begin_ready_state(true);
    }

    fn advance_to_next_stage(&mut self) {
        let stage_done = self.players[self.active_player].stage;
        self.players[self.active_player].stage = stage_done.saturating_add(1);
        self.players[self.active_player].reset_maze_for_next_stage();

        // Intermissions after Stage 2 (Act 1), Stage 5 (Act 2), Stage 9 / 13 / 17 (Act 3)
        let act = match stage_done {
            2 => Some(1),
            5 => Some(2),
            9 | 13 | 17 => Some(3),
            _ => None,
        };
        if let Some(a) = act {
            self.intermission_act = a;
            self.intermission_timer = 0;
            self.mode = GameMode::Intermission;
            self.audio.play_music(MusicKind::Intermission);
        } else {
            self.begin_ready_state(false);
        }
    }

    fn step_intermission(&mut self) {
        self.intermission_timer = self.intermission_timer.wrapping_add(1);
        let max_len = match self.intermission_act {
            1 => 460,
            2 => 440,
            _ => 420,
        };
        if self.intermission_timer >= max_len {
            self.audio.stop_music();
            self.begin_ready_state(false);
        }
    }

    fn step_playing(&mut self, up: bool, down: bool, left: bool, right: bool) {
        self.step_playing_internal(up, down, left, right, false);
    }

    fn step_playing_internal(
        &mut self,
        up: bool,
        down: bool,
        left: bool,
        right: bool,
        is_demo: bool,
    ) {
        let stage = self.players[self.active_player].stage;
        let spec = level_spec(stage);

        // 1. Update desired direction from player input
        let input_dir = if up {
            Some(Dir::Up)
        } else if down {
            Some(Dir::Down)
        } else if left {
            Some(Dir::Left)
        } else if right {
            Some(Dir::Right)
        } else {
            None
        };
        if let Some(d) = input_dir {
            self.pac_desired_dir = Some(d);
            self.pac_desired_ttl = 18;
        } else if self.pac_desired_ttl > 0 {
            self.pac_desired_ttl -= 1;
            if self.pac_desired_ttl == 0 {
                self.pac_desired_dir = None;
            }
        }

        // 2. Scatter / Chase wave progression (paused while any ghost is Frightened!)
        let any_fright = self
            .ghosts
            .iter()
            .any(|g| g.mode == GhostMode::Frightened && g.frightened_timer > 0);
        if !any_fright && self.wave_idx < spec.scatter_chase_frames.len() {
            self.wave_timer = self.wave_timer.wrapping_add(1);
            if self.wave_timer >= spec.scatter_chase_frames[self.wave_idx] {
                self.wave_timer = 0;
                self.wave_idx += 1;
                self.global_chase = self.wave_idx % 2 == 1;
                for g in &mut self.ghosts {
                    if g.mode == GhostMode::Normal {
                        g.reverse_pending = true;
                    }
                }
            }
        }

        // 3. Move Pac-Man (with authentic dot-eat pauses & butter-smooth cornering!)
        if self.pac_pause_frames > 0 {
            self.pac_pause_frames -= 1;
        } else {
            let pac_pct = if any_fright {
                spec.pac_fright_speed
            } else {
                spec.pac_speed
            };
            self.move_pacman(pac_pct * BASE_PX_PER_FRAME);
        }

        // 4. Dot & Energizer eating + fruit trigger
        self.check_eat_dots(spec, is_demo);
        if !is_demo && self.players[self.active_player].dots_remaining == 0 {
            self.mode = GameMode::LevelClear;
            self.state_timer = 130;
            self.audio.set_siren(SirenMode::Off);
            return;
        }

        // 5. Bonus Fruit timer & collection
        if self.fruit_active {
            if self.fruit_timer > 0 {
                self.fruit_timer -= 1;
            }
            if (self.pac_x - FRUIT_X).abs() < 8.0 && (self.pac_y - FRUIT_Y).abs() < 8.0 {
                let (_, _, _, pts) = FRUIT_SPECS[spec.fruit_idx];
                self.fruit_active = false;
                if !is_demo {
                    self.add_score(pts);
                    self.audio.play_sfx(SfxKind::EatFruit);
                }
                self.fruit_popup = Some(FruitPopup {
                    points: pts,
                    timer: 100,
                });
            } else if self.fruit_timer == 0 {
                self.fruit_active = false;
            }
        }

        // 6. Ghost house release logic (dot counters & inactivity timer)
        self.dot_inactivity_timer = self.dot_inactivity_timer.wrapping_add(1);
        self.update_ghost_house_releases(stage);

        // 7. Update all 4 ghosts
        let elroy_tier = self.blinky_elroy_tier(&spec);
        for idx in 0..4 {
            self.step_ghost(idx, &spec, elroy_tier);
        }

        // 8. Check Pac-Man <-> Ghost tile collision
        let pac_tile = Self::screen_to_tile(self.pac_x, self.pac_y);
        for idx in 0..4 {
            let g_tile = Self::screen_to_tile(self.ghosts[idx].x, self.ghosts[idx].y);
            if pac_tile == g_tile {
                match self.ghosts[idx].mode {
                    GhostMode::Frightened => {
                        let pts = 200u32 << (self.pellet_combo.min(3) as u32);
                        let spr = match self.pellet_combo.min(3) {
                            0 => SPR_SCORE_200,
                            1 => SPR_SCORE_400,
                            2 => SPR_SCORE_800,
                            _ => SPR_SCORE_1600,
                        };
                        self.pellet_combo = self.pellet_combo.saturating_add(1);
                        if !is_demo {
                            self.add_score(pts);
                            self.audio.play_sfx(SfxKind::EatGhost);
                        }
                        self.ghosts[idx].mode = GhostMode::Eaten;
                        self.ghosts[idx].frightened_timer = 0;
                        self.ghosts[idx].visible = false;
                        self.pac_visible = false;
                        self.eaten_ghost_idx = Some(idx);
                        self.ghost_popup = Some(GhostScorePopup {
                            x: self.ghosts[idx].x,
                            y: self.ghosts[idx].y,
                            sprite_idx: spr,
                            timer: 55,
                        });
                        if !is_demo {
                            self.mode = GameMode::EatGhostPause;
                            self.state_timer = 55;
                        } else {
                            self.ghosts[idx].visible = true;
                            self.pac_visible = true;
                        }
                        return;
                    }
                    GhostMode::Normal => {
                        if !is_demo {
                            self.mode = GameMode::PlayerDeath;
                            self.state_timer = 140;
                            self.death_frame = 0;
                            self.audio.set_siren(SirenMode::Off);
                        } else {
                            self.attract_timer = 720; // end demo cleanly
                        }
                        return;
                    }
                    _ => {}
                }
            }
        }

        // 9. Update background siren sound
        if !is_demo {
            let any_eaten = self.ghosts.iter().any(|g| g.mode == GhostMode::Eaten || g.mode == GhostMode::EnteringHouse);
            let any_fright_now = self.ghosts.iter().any(|g| g.mode == GhostMode::Frightened);
            if any_eaten {
                self.audio.set_siren(SirenMode::Retreating);
            } else if any_fright_now {
                self.audio.set_siren(SirenMode::Frightened);
            } else {
                let rem = self.players[self.active_player].dots_remaining;
                let tier = match rem {
                    0..=16 => 4,
                    17..=32 => 3,
                    33..=64 => 2,
                    65..=120 => 1,
                    _ => 0,
                };
                self.audio.set_siren(SirenMode::Normal(tier));
            }
        }
    }

    fn move_pacman(&mut self, speed: f32) {
        let mut remaining = speed;
        let mut moved_any = false;

        // Sub-step <= 0.5 px for exact cornering and collision accuracy
        while remaining > 0.0001 {
            let step = remaining.min(0.5);
            remaining -= step;

            let (col, row) = Self::screen_to_tile(self.pac_x, self.pac_y);
            let (cx, cy) = Self::tile_center(col, row);

            // Check desired direction turn (instant reverse OR cornering within 4.0 px of center)
            if let Some(want) = self.pac_desired_dir {
                if want == self.pac_dir.opposite() {
                    self.pac_dir = want;
                    self.pac_desired_dir = None;
                } else if want != self.pac_dir {
                    let (wx, wy) = want.delta();
                    let can_turn_here = Self::is_walkable(col + wx, row + wy);
                    let dist_to_center = if self.pac_dir.is_horizontal() {
                        (self.pac_x - cx).abs()
                    } else {
                        (self.pac_y - cy).abs()
                    };
                    if can_turn_here && dist_to_center <= 4.0 {
                        self.pac_dir = want;
                        self.pac_desired_dir = None;
                    }
                }
            }

            let (dx, dy) = self.pac_dir.delta();
            let next_open = Self::is_walkable(col + dx, row + dy);

            if self.pac_dir.is_horizontal() {
                // Smoothly center Y onto current row's center (corner-cutting diagonal shift!)
                let y_err = cy - self.pac_y;
                if y_err.abs() > 0.001 {
                    let shift = y_err.clamp(-step * 1.25, step * 1.25);
                    self.pac_y += shift;
                    moved_any = true;
                }

                let target_x = self.pac_x + dx as f32 * step;
                if !next_open && ((dx > 0 && target_x > cx) || (dx < 0 && target_x < cx)) {
                    if (self.pac_x - cx).abs() > 0.001 {
                        self.pac_x = cx;
                        moved_any = true;
                    }
                } else {
                    self.pac_x = target_x;
                    moved_any = true;
                }
            } else {
                // Smoothly center X onto current column's center (corner-cutting diagonal shift!)
                let x_err = cx - self.pac_x;
                if x_err.abs() > 0.001 {
                    let shift = x_err.clamp(-step * 1.25, step * 1.25);
                    self.pac_x += shift;
                    moved_any = true;
                }

                let target_y = self.pac_y + dy as f32 * step;
                if !next_open && ((dy > 0 && target_y > cy) || (dy < 0 && target_y < cy)) {
                    if (self.pac_y - cy).abs() > 0.001 {
                        self.pac_y = cy;
                        moved_any = true;
                    }
                } else {
                    self.pac_y = target_y;
                    moved_any = true;
                }
            }

            // Warp tunnel wrap
            if self.pac_x < -4.0 {
                self.pac_x += SCREEN_WIDTH as f32 + 8.0;
            } else if self.pac_x >= SCREEN_WIDTH as f32 + 4.0 {
                self.pac_x -= SCREEN_WIDTH as f32 + 8.0;
            }
        }

        self.pac_mouth_moving = moved_any;
        if moved_any {
            self.pac_anim_tick = self.pac_anim_tick.wrapping_add(1);
        }
    }

    fn check_eat_dots(&mut self, spec: LevelSpec, is_demo: bool) {
        let (col, row) = Self::screen_to_tile(self.pac_x, self.pac_y);
        if !(MAZE_TOP_ROW..MAZE_TOP_ROW + MAZE_ROWS as i32).contains(&row)
            || !(0..MAZE_COLS as i32).contains(&col)
        {
            return;
        }
        let mr = (row - MAZE_TOP_ROW) as usize;
        let mc = col as usize;
        let dot_kind = self.players[self.active_player].dots[mr][mc];
        if dot_kind == 0 {
            return;
        }

        self.players[self.active_player].dots[mr][mc] = 0;
        self.players[self.active_player].dots_eaten += 1;
        self.players[self.active_player].dots_remaining =
            self.players[self.active_player].dots_remaining.saturating_sub(1);
        self.dot_inactivity_timer = 0;

        // Track personal / global ghost house dot counters
        if self.players[self.active_player].global_dot_counter_active {
            self.players[self.active_player].global_dot_counter += 1;
        } else {
            for idx in 1..4 {
                if self.ghosts[idx].mode == GhostMode::InHouse {
                    self.ghosts[idx].personal_dots += 1;
                    break;
                }
            }
        }

        // Fruit spawns at 70 and 170 dots eaten
        let eaten = self.players[self.active_player].dots_eaten;
        if eaten == 70 && !self.players[self.active_player].fruit_spawned_70 {
            self.players[self.active_player].fruit_spawned_70 = true;
            self.fruit_active = true;
            self.fruit_timer = 560; // ~9.3s
        } else if eaten == 170 && !self.players[self.active_player].fruit_spawned_170 {
            self.players[self.active_player].fruit_spawned_170 = true;
            self.fruit_active = true;
            self.fruit_timer = 560;
        }

        if dot_kind == 1 {
            // Normal dot: 10 pts, 1 frame pause
            self.pac_pause_frames = 1;
            if !is_demo {
                self.add_score(10);
                self.waka_toggle = !self.waka_toggle;
                self.audio.play_sfx(if self.waka_toggle {
                    SfxKind::WakaA
                } else {
                    SfxKind::WakaB
                });
            }
        } else {
            // Energizer: 50 pts, 3 frame pause, frighten ghosts!
            self.pac_pause_frames = 3;
            self.pellet_combo = 0;
            if !is_demo {
                self.add_score(50);
                self.waka_toggle = !self.waka_toggle;
                self.audio.play_sfx(if self.waka_toggle {
                    SfxKind::WakaA
                } else {
                    SfxKind::WakaB
                });
            }
            for g in &mut self.ghosts {
                if g.mode == GhostMode::Normal || g.mode == GhostMode::Frightened {
                    g.reverse_pending = true;
                    if spec.fright_frames > 0 {
                        g.mode = GhostMode::Frightened;
                        g.frightened_timer = spec.fright_frames;
                        g.eaten_this_pellet = false;
                    }
                } else if g.mode == GhostMode::InHouse && spec.fright_frames > 0 {
                    g.eaten_this_pellet = false;
                }
            }
        }
    }

    fn update_ghost_house_releases(&mut self, stage: u16) {
        let global_active = self.players[self.active_player].global_dot_counter_active;
        let global_dots = self.players[self.active_player].global_dot_counter;

        let inactivity_limit: u16 = if stage < 5 { 240 } else { 180 };
        let force_release = self.dot_inactivity_timer >= inactivity_limit;
        if force_release {
            self.dot_inactivity_timer = 0;
        }

        for idx in 1..4 {
            if self.ghosts[idx].mode != GhostMode::InHouse {
                continue;
            }
            let ready = if force_release {
                true
            } else if global_active {
                match idx {
                    1 => global_dots >= 7,
                    2 => global_dots >= 17,
                    3 => {
                        if global_dots >= 32 {
                            self.players[self.active_player].global_dot_counter_active = false;
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            } else {
                let limit = match idx {
                    1 => 0,
                    2 => {
                        if stage == 1 {
                            30
                        } else {
                            0
                        }
                    }
                    3 => match stage {
                        1 => 60,
                        2 => 50,
                        _ => 0,
                    },
                    _ => 0,
                };
                self.ghosts[idx].personal_dots >= limit
            };

            if ready {
                self.ghosts[idx].mode = GhostMode::ExitingHouse;
                break; // Release one ghost at a time
            }
        }
    }

    fn blinky_elroy_tier(&self, spec: &LevelSpec) -> u8 {
        if self.ghosts[3].mode == GhostMode::InHouse
            && self.players[self.active_player].global_dot_counter_active
        {
            return 0;
        }
        let rem = self.players[self.active_player].dots_remaining;
        if rem <= spec.elroy2_dots {
            2
        } else if rem <= spec.elroy1_dots {
            1
        } else {
            0
        }
    }

    fn ghost_target_tile(&self, idx: usize, elroy_tier: u8) -> (i32, i32) {
        let g = &self.ghosts[idx];
        if g.mode == GhostMode::Eaten {
            return (13, 14);
        }

        let is_chase = self.global_chase || (idx == 0 && elroy_tier > 0);
        if !is_chase {
            return match g.id {
                GhostId::Blinky => (25, 0),
                GhostId::Pinky => (2, 0),
                GhostId::Inky => (27, 34),
                GhostId::Clyde => (0, 34),
            };
        }

        let (px, py) = Self::screen_to_tile(self.pac_x, self.pac_y);
        match g.id {
            GhostId::Blinky => (px, py),
            GhostId::Pinky => {
                let (dx, dy) = self.pac_dir.delta();
                let mut tx = px + dx * 4;
                let ty = py + dy * 4;
                // Authentic Pac-Man Up-direction overflow bug
                if self.pac_dir == Dir::Up {
                    tx -= 4;
                }
                (tx, ty)
            }
            GhostId::Inky => {
                let (dx, dy) = self.pac_dir.delta();
                let mut ax = px + dx * 2;
                let ay = py + dy * 2;
                if self.pac_dir == Dir::Up {
                    ax -= 2;
                }
                let (bx, by) = Self::screen_to_tile(self.ghosts[0].x, self.ghosts[0].y);
                (ax + (ax - bx), ay + (ay - by))
            }
            GhostId::Clyde => {
                let (cx, cy) = Self::screen_to_tile(g.x, g.y);
                let dist_sq = (cx - px) * (cx - px) + (cy - py) * (cy - py);
                if dist_sq > 64 {
                    (px, py)
                } else {
                    (0, 34)
                }
            }
        }
    }

    fn step_ghost(&mut self, idx: usize, spec: &LevelSpec, elroy_tier: u8) {
        if self.ghosts[idx].mode == GhostMode::Frightened {
            if self.ghosts[idx].frightened_timer > 0 {
                self.ghosts[idx].frightened_timer -= 1;
            }
            if self.ghosts[idx].frightened_timer == 0 {
                self.ghosts[idx].mode = GhostMode::Normal;
            }
        }

        match self.ghosts[idx].mode {
            GhostMode::InHouse => {
                // Gentle bob inside ghost pen
                let g = &mut self.ghosts[idx];
                g.y += g.bounce_dir * 0.45;
                if g.y <= 136.0 {
                    g.y = 136.0;
                    g.bounce_dir = 1.0;
                    g.dir = Dir::Down;
                } else if g.y >= 144.0 {
                    g.y = 144.0;
                    g.bounce_dir = -1.0;
                    g.dir = Dir::Up;
                }
                return;
            }
            GhostMode::ExitingHouse => {
                let g = &mut self.ghosts[idx];
                let spd = 0.65 * BASE_PX_PER_FRAME;
                if (g.x - 112.0).abs() > spd {
                    if g.x < 112.0 {
                        g.x += spd;
                        g.dir = Dir::Right;
                    } else {
                        g.x -= spd;
                        g.dir = Dir::Left;
                    }
                } else {
                    g.x = 112.0;
                    g.y -= spd;
                    g.dir = Dir::Up;
                    if g.y <= HOUSE_DOOR_Y {
                        g.y = HOUSE_DOOR_Y;
                        g.dir = Dir::Left;
                        g.mode = GhostMode::Normal;
                        g.last_tile = (14, 14);
                    }
                }
                return;
            }
            GhostMode::EnteringHouse => {
                let g = &mut self.ghosts[idx];
                let spd = 1.6 * BASE_PX_PER_FRAME;
                if g.y < HOUSE_INTERIOR_Y {
                    g.x = 112.0;
                    g.y = (g.y + spd).min(HOUSE_INTERIOR_Y);
                    g.dir = Dir::Down;
                } else if (g.x - g.home_x).abs() > spd {
                    if g.x < g.home_x {
                        g.x += spd;
                        g.dir = Dir::Right;
                    } else {
                        g.x -= spd;
                        g.dir = Dir::Left;
                    }
                } else {
                    g.x = g.home_x;
                    g.y = HOUSE_INTERIOR_Y;
                    g.mode = GhostMode::ExitingHouse;
                }
                return;
            }
            _ => {}
        }

        // Normal, Frightened, or Eaten movement through maze
        let (col, row) = Self::screen_to_tile(self.ghosts[idx].x, self.ghosts[idx].y);
        let in_tunnel = row == 17 && !(6..22).contains(&col);
        let speed_pct = match self.ghosts[idx].mode {
            GhostMode::Eaten => 1.65,
            GhostMode::Frightened => {
                if in_tunnel {
                    spec.ghost_tunnel_speed
                } else {
                    spec.ghost_fright_speed
                }
            }
            GhostMode::Normal => {
                if in_tunnel {
                    spec.ghost_tunnel_speed
                } else if idx == 0 && elroy_tier == 2 {
                    spec.elroy2_speed
                } else if idx == 0 && elroy_tier == 1 {
                    spec.elroy1_speed
                } else {
                    spec.ghost_speed
                }
            }
            _ => spec.ghost_speed,
        };

        let mut remaining = speed_pct * BASE_PX_PER_FRAME;
        while remaining > 0.0001 {
            let step = remaining.min(0.5);
            remaining -= step;

            let (cur_col, cur_row) = Self::screen_to_tile(self.ghosts[idx].x, self.ghosts[idx].y);
            let (cx, cy) = Self::tile_center(cur_col, cur_row);

            if self.ghosts[idx].mode == GhostMode::Eaten
                && cur_row == 14
                && (self.ghosts[idx].x - 112.0).abs() <= 1.0
            {
                self.ghosts[idx].x = 112.0;
                self.ghosts[idx].y = HOUSE_DOOR_Y;
                self.ghosts[idx].mode = GhostMode::EnteringHouse;
                return;
            }

            let prev_x = self.ghosts[idx].x;
            let prev_y = self.ghosts[idx].y;
            let dir = self.ghosts[idx].dir;
            let (dx, dy) = dir.delta();

            let next_x = prev_x + dx as f32 * step;
            let next_y = prev_y + dy as f32 * step;

            // Detect crossing or reaching the center of (cur_col, cur_row)
            let crossed_center = if dir.is_horizontal() {
                (dx > 0 && prev_x < cx && next_x >= cx)
                    || (dx < 0 && prev_x > cx && next_x <= cx)
                    || (prev_x - cx).abs() < 0.001
            } else {
                (dy > 0 && prev_y < cy && next_y >= cy)
                    || (dy < 0 && prev_y > cy && next_y <= cy)
                    || (prev_y - cy).abs() < 0.001
            };

            self.ghosts[idx].x = next_x;
            self.ghosts[idx].y = next_y;

            if crossed_center && self.ghosts[idx].last_tile != (cur_col, cur_row) {
                self.ghosts[idx].last_tile = (cur_col, cur_row);
                self.ghosts[idx].x = cx;
                self.ghosts[idx].y = cy;

                let chosen_dir = if self.ghosts[idx].reverse_pending {
                    self.ghosts[idx].reverse_pending = false;
                    let opp = dir.opposite();
                    let (ox, oy) = opp.delta();
                    if Self::is_ghost_walkable(cur_col + ox, cur_row + oy, self.ghosts[idx].mode) {
                        opp
                    } else {
                        self.choose_ghost_dir(idx, cur_col, cur_row, dir, elroy_tier)
                    }
                } else {
                    self.choose_ghost_dir(idx, cur_col, cur_row, dir, elroy_tier)
                };
                self.ghosts[idx].dir = chosen_dir;
            }

            // Clamp against wall if needed and wrap tunnel
            let (nc, nr) = Self::screen_to_tile(self.ghosts[idx].x, self.ghosts[idx].y);
            let (ncx, ncy) = Self::tile_center(nc, nr);
            if self.ghosts[idx].dir.is_horizontal() {
                self.ghosts[idx].y = ncy;
            } else {
                self.ghosts[idx].x = ncx;
            }

            if self.ghosts[idx].x < -4.0 {
                self.ghosts[idx].x += SCREEN_WIDTH as f32 + 8.0;
                self.ghosts[idx].last_tile = (-99, -99);
            } else if self.ghosts[idx].x >= SCREEN_WIDTH as f32 + 4.0 {
                self.ghosts[idx].x -= SCREEN_WIDTH as f32 + 8.0;
                self.ghosts[idx].last_tile = (-99, -99);
            }
        }
    }

    fn choose_ghost_dir(
        &mut self,
        idx: usize,
        col: i32,
        row: i32,
        cur_dir: Dir,
        elroy_tier: u8,
    ) -> Dir {
        let mode = self.ghosts[idx].mode;
        let opp = cur_dir.opposite();
        let red_zone_no_up = mode == GhostMode::Normal
            && ((row == 14 || row == 26) && (col == 12 || col == 15));

        let mut candidates = [Dir::Up; 4];
        let mut count = 0usize;
        for d in [Dir::Up, Dir::Left, Dir::Down, Dir::Right] {
            if d == opp {
                continue;
            }
            if d == Dir::Up && red_zone_no_up {
                continue;
            }
            let (dx, dy) = d.delta();
            if Self::is_ghost_walkable(col + dx, row + dy, mode) {
                candidates[count] = d;
                count += 1;
            }
        }

        if count == 0 {
            let (ox, oy) = opp.delta();
            if Self::is_ghost_walkable(col + ox, row + oy, mode) {
                return opp;
            }
            return cur_dir;
        }
        if count == 1 {
            return candidates[0];
        }

        if mode == GhostMode::Frightened {
            let r = (self.next_rng() as usize) % count;
            return candidates[r];
        }

        let (tx, ty) = self.ghost_target_tile(idx, elroy_tier);
        let mut best_dir = candidates[0];
        let mut best_dist = i32::MAX;
        for &d in &candidates[..count] {
            let (dx, dy) = d.delta();
            let nx = col + dx;
            let ny = row + dy;
            let dist = (nx - tx) * (nx - tx) + (ny - ty) * (ny - ty);
            if dist < best_dist {
                best_dist = dist;
                best_dir = d;
            }
        }
        best_dir
    }

    // =========================================================================
    // Software 224x288 RGBA Renderer
    // =========================================================================

    pub fn render(&mut self) {
        self.framebuffer.fill(0);
        for px in self.framebuffer.chunks_exact_mut(4) {
            px[3] = 255;
        }

        self.draw_top_hud();

        match self.mode {
            GameMode::Attract if self.attract_phase != 1 => {
                self.draw_attract_screen();
            }
            GameMode::Intermission => {
                self.draw_intermission();
            }
            _ => {
                self.draw_gameplay_screen();
            }
        }
    }

    fn draw_top_hud(&mut self) {
        // 1UP / HIGH SCORE / 2UP
        let p1_flash = self.mode != GameMode::Attract
            && self.active_player == 0
            && (self.frame_count / 16).is_multiple_of(2);
        let p2_flash = self.mode != GameMode::Attract
            && self.active_player == 1
            && (self.frame_count / 16).is_multiple_of(2);

        if !p1_flash || self.mode == GameMode::Attract {
            self.draw_text(3, 0, "1UP", PAL_TEXT_WHITE);
        }
        self.draw_text(9, 0, "HIGH SCORE", PAL_TEXT_WHITE);
        if self.two_player_game && (!p2_flash || self.mode == GameMode::Attract) {
            self.draw_text(22, 0, "2UP", PAL_TEXT_WHITE);
        } else if self.mode == GameMode::Attract {
            self.draw_text(22, 0, "2UP", PAL_TEXT_WHITE);
        }

        let s1 = if self.players[0].score == 0 {
            "00".to_string()
        } else {
            self.players[0].score.to_string()
        };
        self.draw_text_right(7, 1, &s1, PAL_TEXT_WHITE);

        if self.high_score > 0 {
            let hs = self.high_score.to_string();
            self.draw_text_right(17, 1, &hs, PAL_TEXT_WHITE);
        }

        if self.two_player_game || self.mode == GameMode::Attract {
            let s2 = if self.players[1].score == 0 {
                "00".to_string()
            } else {
                self.players[1].score.to_string()
            };
            self.draw_text_right(26, 1, &s2, PAL_TEXT_WHITE);
        }
    }

    fn draw_attract_screen(&mut self) {
        if self.attract_phase == 2 {
            // Coin inserted / Push Start prompt
            self.draw_text(6, 16, "PUSH START BUTTON", PAL_TEXT_ORANGE);
            let line = if self.free_play || self.credits >= 2 {
                "1 OR 2 PLAYERS"
            } else {
                "1 PLAYER ONLY"
            };
            self.draw_text(7, 20, line, PAL_TEXT_CYAN);
            self.draw_text(4, 24, "BONUS PAC-MAN FOR 10000", PAL_TEXT_PEACH);
            self.draw_bottom_credit();
            return;
        }

        let t = self.attract_timer;
        self.draw_text(7, 5, "CHARACTER / NICKNAME", PAL_TEXT_WHITE);

        let cast: [(u16, usize, &str, &str, usize); 4] = [
            (30, PAL_BLINKY, "-SHADOW", "\"BLINKY\"", PAL_TEXT_RED),
            (110, PAL_PINKY, "-SPEEDY", "\"PINKY\"", PAL_TEXT_PINK),
            (190, PAL_INKY, "-BASHFUL", "\"INKY\"", PAL_TEXT_CYAN),
            (270, PAL_CLYDE, "-POKEY", "\"CLYDE\"", PAL_TEXT_ORANGE),
        ];

        for (i, &(appear_t, g_pal, char_name, nick, txt_pal)) in cast.iter().enumerate() {
            let row = 7 + i * 3;
            if t >= appear_t {
                self.draw_sprite(SPR_GHOST_RIGHT_0, 36, (row * 8) as i32, g_pal, false, false);
            }
            if t >= appear_t + 30 {
                self.draw_text(7, row, char_name, txt_pal);
            }
            if t >= appear_t + 60 {
                self.draw_text(17, row, nick, txt_pal);
            }
        }

        // Points legend
        if t >= 350 {
            self.draw_tile(10, 24, 0x10, PAL_MAZE_BLUE);
            self.draw_text(12, 24, "10", PAL_TEXT_WHITE);
            self.draw_tile(15, 24, 0x5D, PAL_TEXT_WHITE);
            self.draw_tile(16, 24, 0x5E, PAL_TEXT_WHITE);
            self.draw_tile(17, 24, 0x5F, PAL_TEXT_WHITE);

            if (t / 10).is_multiple_of(2) {
                self.draw_tile(10, 26, 0x14, PAL_MAZE_BLUE);
            }
            self.draw_text(12, 26, "50", PAL_TEXT_WHITE);
            self.draw_tile(15, 26, 0x5D, PAL_TEXT_WHITE);
            self.draw_tile(16, 26, 0x5E, PAL_TEXT_WHITE);
            self.draw_tile(17, 26, 0x5F, PAL_TEXT_WHITE);
        }

        // Animated mini-chase on row 20..21
        if t >= 380 {
            let ct = t - 380;
            let energizer_x = 36.0f32;
            if ct < 110 {
                // Chase right -> left toward energizer
                let px = 216.0 - ct as f32 * 1.63;
                self.draw_tile(4, 20, if (ct / 8).is_multiple_of(2) { 0x14 } else { 0x40 }, PAL_MAZE_BLUE);
                self.draw_pacman_sprite(px, 164.0, Dir::Left, (ct / 3) as u16, true);
                for (i, pal) in [PAL_BLINKY, PAL_PINKY, PAL_INKY, PAL_CLYDE].iter().enumerate() {
                    let gx = px + 22.0 + i as f32 * 18.0;
                    let gspr = if (ct / 4).is_multiple_of(2) { SPR_GHOST_LEFT_0 } else { SPR_GHOST_LEFT_1 };
                    self.draw_sprite(gspr, gx as i32 - 8, 156, *pal, false, false);
                }
            } else {
                // Pac-Man ate energizer, now chases frightened ghosts left -> right and eats all 4 (200/400/800/1600)!
                let dt = ct - 110;
                let px = energizer_x + dt as f32 * 1.35;
                self.draw_pacman_sprite(px, 164.0, Dir::Right, (ct / 3) as u16, true);
                for i in 0..4usize {
                    let gx = energizer_x + 22.0 + i as f32 * 16.0 + dt as f32 * 0.55;
                    if px >= gx - 4.0 {
                        if px <= gx + 20.0 {
                            let s = [SPR_SCORE_200, SPR_SCORE_400, SPR_SCORE_800, SPR_SCORE_1600][i];
                            self.draw_sprite(s, gx as i32 - 8, 156, PAL_GHOST_SCORE, false, false);
                        }
                    } else {
                        let fspr = if (ct / 4).is_multiple_of(2) { SPR_GHOST_FRIGHT_0 } else { SPR_GHOST_FRIGHT_1 };
                        self.draw_sprite(fspr, gx as i32 - 8, 156, PAL_FRIGHT_BLUE, false, false);
                    }
                }
            }
        }

        if self.free_play {
            self.draw_text(9, 29, "FREE PLAY", PAL_TEXT_YELLOW);
        } else {
            self.draw_text(4, 29, "INSERT COIN OR PRESS 1", PAL_TEXT_ORANGE);
        }
        self.draw_bottom_credit();
    }

    fn draw_gameplay_screen(&mut self) {
        let flash_white = self.mode == GameMode::LevelClear
            && self.state_timer < 96
            && (self.state_timer / 10).is_multiple_of(2);
        let maze_pal = if flash_white { PAL_MAZE_WHITE } else { PAL_MAZE_BLUE };

        // 1. Maze walls & ghost house gate
        for mr in 0..MAZE_ROWS {
            for mc in 0..MAZE_COLS {
                let tile = MAZE_TILES[mr][mc];
                if tile != 0x40 {
                    let pal = if tile == 0xCE || tile == 0xCF {
                        PAL_GHOST_DOOR
                    } else {
                        maze_pal
                    };
                    self.draw_tile(mc, mr + MAZE_TOP_ROW as usize, tile as usize, pal);
                }
            }
        }

        // 2. Remaining dots & blinking energizers
        let energizer_on = self.mode == GameMode::StartIntro
            || self.mode == GameMode::Ready
            || (self.frame_count / 10).is_multiple_of(2);
        for mr in 0..MAZE_ROWS {
            for mc in 0..MAZE_COLS {
                match self.players[self.active_player].dots[mr][mc] {
                    1 => self.draw_tile(mc, mr + MAZE_TOP_ROW as usize, 0x10, PAL_MAZE_BLUE),
                    2 if energizer_on => {
                        self.draw_tile(mc, mr + MAZE_TOP_ROW as usize, 0x14, PAL_MAZE_BLUE)
                    }
                    _ => {}
                }
            }
        }

        // 3. Bonus fruit or fruit score popup
        let spec = level_spec(self.players[self.active_player].stage);
        if self.fruit_active {
            let (fspr, fpal, _, _) = FRUIT_SPECS[spec.fruit_idx];
            self.draw_sprite(fspr, FRUIT_X as i32 - 8, FRUIT_Y as i32 - 8, fpal, false, false);
        } else if let Some(fp) = &self.fruit_popup {
            self.draw_fruit_score_tiles(fp.points);
        }

        // 4. Status banners (PLAYER ONE / READY! / GAME OVER)
        if self.mode == GameMode::StartIntro {
            if self.state_timer > 120 {
                let p_str = if self.active_player == 0 {
                    "PLAYER ONE"
                } else {
                    "PLAYER TWO"
                };
                self.draw_text(9, 14, p_str, PAL_TEXT_CYAN);
            }
            self.draw_text(11, 20, "READY!", PAL_TEXT_YELLOW);
        } else if self.mode == GameMode::Ready {
            self.draw_text(11, 20, "READY!", PAL_TEXT_YELLOW);
        } else if self.mode == GameMode::GameOver {
            self.draw_text(9, 20, "GAME  OVER", PAL_TEXT_RED);
        }

        // 5. Ghosts (and eaten ghost score popup)
        if let Some(gp) = &self.ghost_popup {
            self.draw_sprite(gp.sprite_idx, gp.x as i32 - 8, gp.y as i32 - 8, PAL_GHOST_SCORE, false, false);
        }
        let ghosts = self.ghosts.clone();
        for g in &ghosts {
            if !g.visible {
                continue;
            }
            self.draw_ghost(g, &spec);
        }

        // 6. Pac-Man
        if self.pac_visible {
            if self.mode == GameMode::PlayerDeath && self.state_timer <= 110 {
                let idx = SPR_PAC_DEATH_FRAMES[self.death_frame.min(SPR_PAC_DEATH_FRAMES.len() - 1)];
                self.draw_sprite(idx, self.pac_x as i32 - 8, self.pac_y as i32 - 8, PAL_PACMAN, false, false);
            } else {
                self.draw_pacman_sprite(
                    self.pac_x,
                    self.pac_y,
                    self.pac_dir,
                    self.pac_anim_tick,
                    self.pac_mouth_moving,
                );
            }
        }

        // 7. Bottom HUD: Extra lives + recent fruit strip (or Credit / Demo banner)
        if self.mode == GameMode::Attract {
            self.draw_text(10, 20, "DEMO PLAY", PAL_TEXT_YELLOW);
            self.draw_bottom_credit();
        } else {
            self.draw_bottom_lives_and_fruits();
        }
    }

    fn draw_intermission(&mut self) {
        let t = self.intermission_timer as f32;
        match self.intermission_act {
            1 => {
                // Act I: Blinky chases Pac-Man right->left, then Giant Pac-Man chases frightened Blinky left->right
                if t < 220.0 {
                    let px = 220.0 - t * 1.35;
                    let bx = px + 26.0 + (t * 0.08).min(8.0);
                    self.draw_pacman_sprite(px, 148.0, Dir::Left, (t as u16) / 3, true);
                    let spr = if ((t as u64) / 4).is_multiple_of(2) {
                        SPR_GHOST_LEFT_0
                    } else {
                        SPR_GHOST_LEFT_1
                    };
                    self.draw_sprite(spr, bx as i32 - 8, 140, PAL_BLINKY, false, false);
                } else {
                    let dt = t - 220.0;
                    let bx = -12.0 + dt * 1.15;
                    let px = bx - 44.0 - dt * 0.15;
                    let fspr = if ((t as u64) / 4).is_multiple_of(2) {
                        SPR_GHOST_FRIGHT_0
                    } else {
                        SPR_GHOST_FRIGHT_1
                    };
                    self.draw_sprite(fspr, bx as i32 - 8, 140, PAL_FRIGHT_BLUE, false, false);
                    // Giant 32x32 Pac-Man!
                    let phase = ((t as u16) / 4) % 4;
                    let quads = match phase {
                        0 => SPR_GIANT_PAC_CLOSED,
                        1 | 3 => SPR_GIANT_PAC_HALF,
                        _ => SPR_GIANT_PAC_WIDE,
                    };
                    let gx = px as i32 - 16;
                    let gy = 132;
                    self.draw_sprite(quads[0], gx, gy, PAL_GIANT_PACMAN, false, false);
                    self.draw_sprite(quads[1], gx + 16, gy, PAL_GIANT_PACMAN, false, false);
                    self.draw_sprite(quads[2], gx, gy + 16, PAL_GIANT_PACMAN, false, false);
                    self.draw_sprite(quads[3], gx + 16, gy + 16, PAL_GIANT_PACMAN, false, false);
                }
            }
            2 => {
                // Act II: Blinky chases Pac-Man and snags robe on nail
                let nail_x = 112;
                let px = 220.0 - t * 1.25;
                self.draw_pacman_sprite(px, 148.0, Dir::Left, (t as u16) / 3, true);

                let bx = 250.0 - t * 1.15;
                if bx > (nail_x + 8) as f32 {
                    self.draw_sprite(SPR_NAIL_SNAG, nail_x - 8, 140, PAL_BLINKY, false, false);
                    let spr = if ((t as u64) / 4).is_multiple_of(2) {
                        SPR_GHOST_LEFT_0
                    } else {
                        SPR_GHOST_LEFT_1
                    };
                    self.draw_sprite(spr, bx as i32 - 8, 140, PAL_BLINKY, false, false);
                } else if t < 310.0 {
                    // Snagged!
                    let snag_spr = if ((t as u64) / 6).is_multiple_of(2) {
                        SPR_GHOST_SNAG_0
                    } else {
                        SPR_GHOST_SNAG_1
                    };
                    self.draw_sprite(snag_spr, nail_x - 8, 140, PAL_BLINKY, false, false);
                } else {
                    // Torn robe exposing leg
                    let spr = if ((t as u64) / 8).is_multiple_of(2) {
                        SPR_GHOST_TORN_0
                    } else {
                        SPR_GHOST_TORN_1
                    };
                    self.draw_sprite(spr, nail_x - 8, 140, PAL_BLINKY, false, false);
                }
            }
            _ => {
                // Act III: Patched Blinky chases Pac-Man left, then runs back naked dragging robe
                if t < 200.0 {
                    let px = 220.0 - t * 1.35;
                    let bx = px + 34.0;
                    self.draw_pacman_sprite(px, 148.0, Dir::Left, (t as u16) / 3, true);
                    let spr = if ((t as u64) / 4).is_multiple_of(2) {
                        SPR_GHOST_PATCHED_0
                    } else {
                        SPR_GHOST_PATCHED_1
                    };
                    self.draw_sprite(spr, bx as i32 - 8, 140, PAL_BLINKY, false, false);
                } else {
                    let dt = t - 200.0;
                    let bx = -16.0 + dt * 1.35;
                    let spr = if ((t as u64) / 4).is_multiple_of(2) {
                        SPR_GHOST_NAKED_0
                    } else {
                        SPR_GHOST_NAKED_1
                    };
                    self.draw_sprite(spr, bx as i32 - 8, 140, PAL_BLINKY, false, false);
                }
            }
        }
        self.draw_bottom_lives_and_fruits();
    }

    fn draw_bottom_lives_and_fruits(&mut self) {
        let lives = self.players[self.active_player].lives;
        let show_lives = if matches!(self.mode, GameMode::StartIntro | GameMode::Playing | GameMode::Ready | GameMode::EatGhostPause) {
            lives.saturating_sub(1)
        } else {
            lives
        }
        .min(5);

        for i in 0..show_lives as usize {
            let col = 2 + i * 2;
            self.draw_tile(col, 34, 0x21, PAL_PACMAN);
            self.draw_tile(col + 1, 34, 0x20, PAL_PACMAN);
            self.draw_tile(col, 35, 0x23, PAL_PACMAN);
            self.draw_tile(col + 1, 35, 0x22, PAL_PACMAN);
        }

        // Bottom-right fruit history strip (up to 7 stages)
        let stage = self.players[self.active_player].stage;
        let first_stage = stage.saturating_sub(6).max(1);
        let count = (stage - first_stage + 1) as usize;
        for i in 0..count {
            let s = first_stage + i as u16;
            let fidx = level_spec(s).fruit_idx;
            let (_, fpal, tile_base, _) = FRUIT_SPECS[fidx];
            let col = 24 - i * 2;
            self.draw_tile(col, 34, tile_base + 1, fpal);
            self.draw_tile(col + 1, 34, tile_base, fpal);
            self.draw_tile(col, 35, tile_base + 3, fpal);
            self.draw_tile(col + 1, 35, tile_base + 2, fpal);
        }
    }

    fn draw_bottom_credit(&mut self) {
        if self.free_play {
            self.draw_text(2, 35, "FREE PLAY", PAL_TEXT_WHITE);
        } else {
            let s = format!("CREDIT {:>2}", self.credits);
            self.draw_text(2, 35, &s, PAL_TEXT_WHITE);
        }
    }

    fn draw_fruit_score_tiles(&mut self, pts: u32) {
        // Draw centered around row 20, cols 12..16 using ROM tiles 0x81..0x8E
        let tiles: &[usize] = match pts {
            100 => &[0x81, 0x85],
            300 => &[0x82, 0x85],
            500 => &[0x83, 0x85],
            700 => &[0x84, 0x85],
            1000 => &[0x86, 0x8D, 0x8E],
            2000 => &[0x87, 0x88, 0x8D, 0x8E],
            3000 => &[0x89, 0x8A, 0x8D, 0x8E],
            _ => &[0x8B, 0x8C, 0x8D, 0x8E],
        };
        let start_col = if tiles.len() <= 2 { 13 } else { 12 };
        for (i, &t) in tiles.iter().enumerate() {
            self.draw_tile(start_col + i, 20, t, PAL_TEXT_PINK);
        }
    }

    fn draw_pacman_sprite(&mut self, x: f32, y: f32, dir: Dir, anim_tick: u16, moving: bool) {
        let phase = if !moving { 1 } else { (anim_tick / 2) % 4 };
        let (spr, fx, fy) = match phase {
            0 => (SPR_PAC_CLOSED, false, false),
            1 | 3 => match dir {
                Dir::Right => (SPR_PAC_HALF_HORIZ, false, false),
                Dir::Left => (SPR_PAC_HALF_HORIZ, true, false),
                Dir::Down => (SPR_PAC_HALF_VERT, false, false),
                Dir::Up => (SPR_PAC_HALF_VERT, false, true),
            },
            _ => match dir {
                Dir::Right => (SPR_PAC_WIDE_HORIZ, false, false),
                Dir::Left => (SPR_PAC_WIDE_HORIZ, true, false),
                Dir::Down => (SPR_PAC_WIDE_VERT, false, false),
                Dir::Up => (SPR_PAC_WIDE_VERT, false, true),
            },
        };
        self.draw_sprite(spr, x as i32 - 8, y as i32 - 8, PAL_PACMAN, fx, fy);
    }

    fn draw_ghost(&mut self, g: &Ghost, spec: &LevelSpec) {
        let step = ((self.frame_count / 6) % 2) as usize;
        let (spr, pal) = match g.mode {
            GhostMode::Frightened => {
                let flash_start = spec.fright_flashes as u16 * 28;
                let white = g.frightened_timer <= flash_start
                    && (g.frightened_timer / 14).is_multiple_of(2);
                (
                    if step == 0 {
                        SPR_GHOST_FRIGHT_0
                    } else {
                        SPR_GHOST_FRIGHT_1
                    },
                    if white { PAL_FRIGHT_WHITE } else { PAL_FRIGHT_BLUE },
                )
            }
            GhostMode::Eaten | GhostMode::EnteringHouse => {
                let s = match g.dir {
                    Dir::Right => SPR_GHOST_RIGHT_0,
                    Dir::Left => SPR_GHOST_LEFT_0,
                    Dir::Up => SPR_GHOST_UP_0,
                    Dir::Down => SPR_GHOST_DOWN_0,
                };
                (s, PAL_EYES)
            }
            _ => {
                let s = match (g.dir, step) {
                    (Dir::Right, 0) => SPR_GHOST_RIGHT_0,
                    (Dir::Right, _) => SPR_GHOST_RIGHT_1,
                    (Dir::Left, 0) => SPR_GHOST_LEFT_0,
                    (Dir::Left, _) => SPR_GHOST_LEFT_1,
                    (Dir::Up, 0) => SPR_GHOST_UP_0,
                    (Dir::Up, _) => SPR_GHOST_UP_1,
                    (Dir::Down, 0) => SPR_GHOST_DOWN_0,
                    (Dir::Down, _) => SPR_GHOST_DOWN_1,
                };
                let p = match g.id {
                    GhostId::Blinky => PAL_BLINKY,
                    GhostId::Pinky => PAL_PINKY,
                    GhostId::Inky => PAL_INKY,
                    GhostId::Clyde => PAL_CLYDE,
                };
                (s, p)
            }
        };
        self.draw_sprite(spr, g.x as i32 - 8, g.y as i32 - 8, pal, false, false);
    }

    fn draw_text(&mut self, col: usize, row: usize, s: &str, pal_idx: usize) {
        for (i, ch) in s.chars().enumerate() {
            let c = col + i;
            if c < MAZE_COLS && row < 36 {
                self.draw_tile(c, row, char_to_tile(ch), pal_idx);
            }
        }
    }

    fn draw_text_right(&mut self, right_col: usize, row: usize, s: &str, pal_idx: usize) {
        let len = s.chars().count();
        let start_col = right_col.saturating_sub(len);
        self.draw_text(start_col, row, s, pal_idx);
    }

    fn draw_tile(&mut self, col: usize, row: usize, tile_idx: usize, pal_idx: usize) {
        if col >= MAZE_COLS || row >= 36 {
            return;
        }
        let tile = &BG_TILES[tile_idx & 0xFF];
        let pal = PALETTE_TABLE[pal_idx & 0x1F];
        let x0 = col * 8;
        let y0 = row * 8;
        for ty in 0..8 {
            for tx in 0..8 {
                let cidx = tile[ty * 8 + tx];
                if cidx == 0 {
                    continue;
                }
                let rgb = MASTER_PALETTE[pal[cidx as usize] as usize & 0x0F];
                let off = ((y0 + ty) * SCREEN_WIDTH + (x0 + tx)) * 4;
                self.framebuffer[off] = rgb[0];
                self.framebuffer[off + 1] = rgb[1];
                self.framebuffer[off + 2] = rgb[2];
            }
        }
    }

    fn draw_sprite(
        &mut self,
        spr_idx: usize,
        x0: i32,
        y0: i32,
        pal_idx: usize,
        flip_x: bool,
        flip_y: bool,
    ) {
        let spr = &SPRITES[spr_idx & 0x3F];
        let pal = PALETTE_TABLE[pal_idx & 0x1F];
        for sy in 0..16 {
            let dy = y0 + sy;
            if !(0..SCREEN_HEIGHT as i32).contains(&dy) {
                continue;
            }
            let src_y = if flip_y { 15 - sy } else { sy } as usize;
            for sx in 0..16 {
                let dx = x0 + sx;
                if !(0..SCREEN_WIDTH as i32).contains(&dx) {
                    continue;
                }
                let src_x = if flip_x { 15 - sx } else { sx } as usize;
                let cidx = spr[src_y * 16 + src_x];
                if cidx == 0 {
                    continue;
                }
                // Eyes palette sets color 3 to 0 (black/transparent body)
                if pal_idx == PAL_EYES && cidx == 3 {
                    continue;
                }
                let rgb = MASTER_PALETTE[pal[cidx as usize] as usize & 0x0F];
                let off = (dy as usize * SCREEN_WIDTH + dx as usize) * 4;
                self.framebuffer[off] = rgb[0];
                self.framebuffer[off + 1] = rgb[1];
                self.framebuffer[off + 2] = rgb[2];
            }
        }
    }
}
