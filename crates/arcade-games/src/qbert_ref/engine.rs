#![allow(dead_code, unused_imports, clippy::all)]
//! Standalone native Q*bert arcade simulation and software isometric renderer.
//! Renders into a 240x256 RGBA framebuffer (post-processed on GPU via `gpu::GpuPresenter`).

use crate::qbert_ref::assets::{
    bg_tile_pixel, font_glyph_pixel, sprite_pixel, CubeColorScheme, BG_ARROW_LEFT, BG_ARROW_RIGHT,
    BG_LIFE_FEET, BG_LIFE_HEAD, LEVEL_SCHEMES, MASTER_PALETTE, SP_COILY_DL_COIL,
    SP_COILY_DL_JUMP_BOT, SP_COILY_DL_JUMP_TOP, SP_COILY_DR_COIL, SP_COILY_DR_JUMP_BOT,
    SP_COILY_DR_JUMP_TOP, SP_COILY_UL_COIL, SP_COILY_UL_JUMP_BOT, SP_COILY_UL_JUMP_TOP,
    SP_COILY_UR_COIL, SP_COILY_UR_JUMP_BOT, SP_COILY_UR_JUMP_TOP, SP_DISC_BASE, SP_EGG_ROUND,
    SP_EGG_SQUISH, SP_GREEN_BALL_ROUND, SP_GREEN_BALL_SQUISH, SP_LOGO_B, SP_LOGO_E, SP_LOGO_Q,
    SP_LOGO_R, SP_LOGO_STAR, SP_LOGO_T, SP_QBERT_DL_HOP, SP_QBERT_DL_STAND, SP_QBERT_DR_HOP,
    SP_QBERT_DR_STAND, SP_QBERT_UL_HOP, SP_QBERT_UL_STAND, SP_QBERT_UR_HOP, SP_QBERT_UR_STAND,
    SP_RED_BALL_ROUND, SP_RED_BALL_SQUISH, SP_SAM_DL_BASE, SP_SAM_DR_BASE, SP_SLICK_DL_BASE,
    SP_SLICK_DR_BASE, SP_SWEAR_BOT_L, SP_SWEAR_BOT_M, SP_SWEAR_BOT_R, SP_SWEAR_TOP_L,
    SP_SWEAR_TOP_M, SP_SWEAR_TOP_R, SP_UGG_LEFT_BASE, SP_UGG_UL_BASE, SP_WRONGWAY_RIGHT_BASE,
    SP_WRONGWAY_UR_BASE,
};
use crate::qbert_ref::audio::{QbertAudio, SAMPLES_PER_FRAME};

pub const WIDTH: usize = 240;
pub const HEIGHT: usize = 256;
pub const PYRAMID_ROWS: usize = 7;
pub const NUM_CUBES: usize = 28;

const APEX_X: i32 = 120;
const APEX_Y: i32 = 58;
const CUBE_HALF_W: i32 = 16;
const CUBE_ROW_H: i32 = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub ul: bool,
    pub ur: bool,
    pub dl: bool,
    pub dr: bool,
    pub action: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_ul: bool,
    pub p2_ur: bool,
    pub p2_dl: bool,
    pub p2_dr: bool,
    pub p2_action: bool,
    pub coin1: bool,
    pub coin2: bool,
    pub start1: bool,
    pub start2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Attract,
    Ready,
    Playing,
    DiscRide,
    PlayerSwearing,
    PlayerFalling,
    RoundClear,
    HighScoreEntry,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HopDir {
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
}

impl HopDir {
    pub fn step(self, row: i32, col: i32) -> (i32, i32) {
        match self {
            Self::UpLeft => (row - 1, col - 1),
            Self::UpRight => (row - 1, col),
            Self::DownLeft => (row + 1, col),
            Self::DownRight => (row + 1, col + 1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlyingDisc {
    pub side_left: bool,
    pub row: i32, // 1..=6 pyramid row beside which this disc floats
    pub active: bool,
}

impl FlyingDisc {
    /// Virtual pyramid off-grid coordinate `(nr, nc)` that lands Q*bert on this disc.
    pub fn trigger_coord(&self) -> (i32, i32) {
        if self.side_left {
            // Hopping UpLeft from (row, 0) goes to (row - 1, -1)
            (self.row - 1, -1)
        } else {
            // Hopping UpRight from (row, row) goes to (row - 1, row)
            (self.row - 1, self.row)
        }
    }

    pub fn screen_pos(&self) -> (f32, f32) {
        let (tr, tc) = self.trigger_coord();
        let (x, y) = cube_screen_center(tr, tc);
        (x as f32, y as f32 - 2.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    RedBall,
    GreenBall,
    CoilyEgg,
    CoilySnake,
    Slick,
    Sam,
    Ugg,
    Wrongway,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub row: i32,
    pub col: i32,
    pub from_x: f32,
    pub from_y: f32,
    pub to_x: f32,
    pub to_y: f32,
    pub x: f32,
    pub y: f32,
    pub hop_frame: u16,
    pub hop_duration: u16,
    pub pause_timer: u16,
    pub facing: HopDir,
    pub sideways_flat: bool,
    pub falling_off: bool,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct ScorePopup {
    pub x: i32,
    pub y: i32,
    pub text: String,
    pub timer: u16,
    pub color: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub score: u32,
    pub level: u32,
    pub round: u32,
}

#[derive(Clone, Debug)]
pub struct PlayerProgress {
    pub score: u32,
    pub lives: i32,
    pub level: u32, // 1..=9
    pub round: u32, // 1..=4 within each level
    pub cubes: [u8; NUM_CUBES], // 0 = initial, 1 = mid, 2 = target
    pub discs: Vec<FlyingDisc>,
    pub next_extra_life: u32,
}

impl PlayerProgress {
    pub fn new() -> Self {
        let mut p = Self {
            score: 0,
            lives: 3,
            level: 1,
            round: 1,
            cubes: [0; NUM_CUBES],
            discs: Vec::new(),
            next_extra_life: 8_000,
        };
        p.init_board();
        p
    }

    pub fn scheme(&self) -> CubeColorScheme {
        let idx = ((self.level.saturating_sub(1) as usize) * 4
            + (self.round.saturating_sub(1) as usize))
            % LEVEL_SCHEMES.len();
        LEVEL_SCHEMES[idx]
    }

    pub fn needs_two_steps(&self) -> bool {
        self.level == 2 || self.level >= 4
    }

    pub fn revert_behavior(&self) -> u8 {
        // 0 = stays at target, 1 = reverts 2 -> 1, 2 = reverts 2 -> 0
        if self.level <= 2 {
            0
        } else if self.level == 4 {
            1
        } else {
            2
        }
    }

    pub fn init_board(&mut self) {
        self.cubes = [0; NUM_CUBES];
        self.discs.clear();
        // Classic flying discs on left and right flanks
        let left_row = match self.round {
            1 => 4,
            2 => 3,
            3 => 5,
            _ => 2,
        };
        let right_row = match self.round {
            1 => 4,
            2 => 5,
            3 => 2,
            _ => 6,
        };
        self.discs.push(FlyingDisc {
            side_left: true,
            row: left_row,
            active: true,
        });
        self.discs.push(FlyingDisc {
            side_left: false,
            row: right_row,
            active: true,
        });
        if self.level >= 2 && self.round >= 3 {
            self.discs.push(FlyingDisc {
                side_left: true,
                row: 6,
                active: true,
            });
        }
    }

    pub fn all_cubes_at_target(&self) -> bool {
        self.cubes.iter().all(|&c| c == 2)
    }
}

impl Default for PlayerProgress {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
pub fn cube_index(row: i32, col: i32) -> Option<usize> {
    if (0..PYRAMID_ROWS as i32).contains(&row) && (0..=row).contains(&col) {
        let r = row as usize;
        Some(r * (r + 1) / 2 + col as usize)
    } else {
        None
    }
}

#[inline]
pub fn cube_screen_center(row: i32, col: i32) -> (i32, i32) {
    let x = APEX_X + (col * 2 - row) * CUBE_HALF_W;
    let y = APEX_Y + row * CUBE_ROW_H;
    (x, y)
}

pub struct QbertGame {
    pub state: GameState,
    pub free_play: bool,
    pub credits: u8,
    pub num_players: usize,
    pub active_player: usize,
    pub players: [PlayerProgress; 2],
    pub high_score: u32,
    pub high_scores: Vec<HighScoreEntry>,

    // Q*bert actor state
    pub q_row: i32,
    pub q_col: i32,
    pub q_last_safe_row: i32,
    pub q_last_safe_col: i32,
    pub q_x: f32,
    pub q_y: f32,
    pub q_from_x: f32,
    pub q_from_y: f32,
    pub q_to_x: f32,
    pub q_to_y: f32,
    pub q_facing: HopDir,
    pub q_hop_frame: u16,
    pub q_hop_duration: u16,
    pub q_fall_behind: bool,
    pub q_fall_vy: f32,

    // Disc ride state & Coily bait coordinate
    pub disc_start_x: f32,
    pub disc_start_y: f32,
    pub disc_timer: u16,
    pub disc_bait: Option<(i32, i32)>,

    // Enemies, freeze timer & spawn cadence
    pub enemies: Vec<Enemy>,
    pub freeze_timer: u16,
    pub spawn_timer: u16,
    pub spawn_seq: u32,
    pub popups: Vec<ScorePopup>,

    // High score entry
    pub hs_initials: [char; 3],
    pub hs_cursor: usize,
    pub hs_cooldown: u8,

    pub state_timer: u16,
    pub frame_count: u64,
    rng_state: u64,
    prev_coin1: bool,
    prev_coin2: bool,
    prev_start1: bool,
    prev_start2: bool,
    prev_hs_act: bool,

    pub audio: QbertAudio,
    pub last_audio_samples: [f32; SAMPLES_PER_FRAME],
    pub framebuffer: Vec<u8>,
}

impl QbertGame {
    pub fn new(free_play: bool) -> Self {
        let high_scores = vec![
            HighScoreEntry { initials: ['Q', 'B', 'T'], score: 24_500, level: 3, round: 2 },
            HighScoreEntry { initials: ['N', 'O', 'S'], score: 18_200, level: 2, round: 4 },
            HighScoreEntry { initials: ['H', 'O', 'P'], score: 13_750, level: 2, round: 1 },
            HighScoreEntry { initials: ['D', 'S', 'C'], score: 9_600, level: 1, round: 4 },
            HighScoreEntry { initials: ['P', 'Y', 'R'], score: 6_400, level: 1, round: 2 },
        ];
        let (ax, ay) = cube_screen_center(0, 0);
        let mut game = Self {
            state: GameState::Attract,
            free_play,
            credits: 0,
            num_players: 1,
            active_player: 0,
            players: [PlayerProgress::new(), PlayerProgress::new()],
            high_score: 24_500,
            high_scores,
            q_row: 0,
            q_col: 0,
            q_last_safe_row: 0,
            q_last_safe_col: 0,
            q_x: ax as f32,
            q_y: ay as f32,
            q_from_x: ax as f32,
            q_from_y: ay as f32,
            q_to_x: ax as f32,
            q_to_y: ay as f32,
            q_facing: HopDir::DownRight,
            q_hop_frame: 0,
            q_hop_duration: 14,
            q_fall_behind: false,
            q_fall_vy: 0.0,
            disc_start_x: 0.0,
            disc_start_y: 0.0,
            disc_timer: 0,
            disc_bait: None,
            enemies: Vec::new(),
            freeze_timer: 0,
            spawn_timer: 55,
            spawn_seq: 0,
            popups: Vec::new(),
            hs_initials: ['A', 'A', 'A'],
            hs_cursor: 0,
            hs_cooldown: 0,
            state_timer: 0,
            frame_count: 0,
            rng_state: 0x0BEE_7711_CAFE_55AA,
            prev_coin1: false,
            prev_coin2: false,
            prev_start1: false,
            prev_start2: false,
            prev_hs_act: false,
            audio: QbertAudio::new(),
            last_audio_samples: [0.0; SAMPLES_PER_FRAME],
            framebuffer: vec![0; WIDTH * HEIGHT * 4],
        };
        game.render();
        game
    }

    pub fn active(&self) -> &PlayerProgress {
        &self.players[self.active_player]
    }

    pub fn active_mut(&mut self) -> &mut PlayerProgress {
        &mut self.players[self.active_player]
    }

    pub fn toggle_free_play(&mut self) -> bool {
        self.free_play = !self.free_play;
        self.free_play
    }

    fn next_rand(&mut self) -> u64 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rng_state >> 16
    }

    pub fn add_score(&mut self, pts: u32) {
        let mut extra = false;
        {
            let p = &mut self.players[self.active_player];
            p.score = p.score.saturating_add(pts);
            while p.score >= p.next_extra_life {
                p.lives += 1;
                p.next_extra_life = p.next_extra_life.saturating_add(14_000);
                extra = true;
            }
            if p.score > self.high_score {
                self.high_score = p.score;
            }
        }
        if extra {
            self.audio.play_extra_life();
        }
    }

    fn place_qbert_at(&mut self, row: i32, col: i32) {
        let (cx, cy) = cube_screen_center(row, col);
        self.q_row = row;
        self.q_col = col;
        self.q_last_safe_row = row;
        self.q_last_safe_col = col;
        self.q_x = cx as f32;
        self.q_y = cy as f32;
        self.q_from_x = self.q_x;
        self.q_from_y = self.q_y;
        self.q_to_x = self.q_x;
        self.q_to_y = self.q_y;
        self.q_hop_frame = 0;
        self.q_facing = HopDir::DownRight;
        self.disc_bait = None;
    }

    fn reset_round_actors(&mut self, respawn_at_safe: bool) {
        let (r, c) = if respawn_at_safe {
            (self.q_last_safe_row, self.q_last_safe_col)
        } else {
            (0, 0)
        };
        self.place_qbert_at(r, c);
        self.enemies.clear();
        self.popups.clear();
        self.freeze_timer = 0;
        self.spawn_timer = 45;
        self.spawn_seq = 0;
        self.audio.set_disc_ride(false);
    }

    fn start_new_game(&mut self, num_players: usize) {
        self.num_players = num_players.clamp(1, 2);
        self.active_player = 0;
        self.players = [PlayerProgress::new(), PlayerProgress::new()];
        self.reset_round_actors(false);
        self.state = GameState::Ready;
        self.state_timer = 65;
        self.audio.play_round_start();
    }

    /// Resolves directional inputs into one of Q*bert's 4 diagonal pyramid hop directions.
    pub fn resolve_hop_dir(inp: &GameInputs, player_two: bool) -> Option<HopDir> {
        let (up, down, left, right, ul, ur, dl, dr) = if player_two {
            (
                inp.p2_up, inp.p2_down, inp.p2_left, inp.p2_right,
                inp.p2_ul, inp.p2_ur, inp.p2_dl, inp.p2_dr,
            )
        } else {
            (
                inp.up, inp.down, inp.left, inp.right,
                inp.ul, inp.ur, inp.dl, inp.dr,
            )
        };

        if ul || (up && left) {
            Some(HopDir::UpLeft)
        } else if ur || (up && right) {
            Some(HopDir::UpRight)
        } else if dl || (down && left) {
            Some(HopDir::DownLeft)
        } else if dr || (down && right) {
            Some(HopDir::DownRight)
        } else if up {
            Some(HopDir::UpRight)
        } else if left {
            Some(HopDir::UpLeft)
        } else if down {
            Some(HopDir::DownLeft)
        } else if right {
            Some(HopDir::DownRight)
        } else {
            None
        }
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin1_edge = inputs.coin1 && !self.prev_coin1;
        let coin2_edge = inputs.coin2 && !self.prev_coin2;
        let start1_edge = inputs.start1 && !self.prev_start1;
        let start2_edge = inputs.start2 && !self.prev_start2;
        self.prev_coin1 = inputs.coin1;
        self.prev_coin2 = inputs.coin2;
        self.prev_start1 = inputs.start1;
        self.prev_start2 = inputs.start2;

        if coin1_edge || coin2_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.audio.play_coin();
        }

        for pop in &mut self.popups {
            pop.timer = pop.timer.saturating_sub(1);
        }
        self.popups.retain(|p| p.timer > 0);

        match self.state {
            GameState::Attract => {
                if start1_edge && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.start_new_game(1);
                } else if start2_edge && (self.free_play || self.credits >= 2) {
                    if !self.free_play {
                        self.credits -= 2;
                    }
                    self.start_new_game(2);
                }
            }
            GameState::Ready => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Playing;
                }
            }
            GameState::Playing => {
                self.update_playing(&inputs);
            }
            GameState::DiscRide => {
                self.update_disc_ride();
            }
            GameState::PlayerSwearing => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.lose_life(true);
                }
            }
            GameState::PlayerFalling => {
                self.q_x += (self.q_to_x - self.q_from_x) * 0.04;
                self.q_y += self.q_fall_vy;
                self.q_fall_vy += 0.28;
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.lose_life(true);
                }
            }
            GameState::RoundClear => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.advance_round();
                }
            }
            GameState::HighScoreEntry => {
                self.update_high_score_entry(&inputs);
            }
            GameState::GameOver => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Attract;
                }
            }
        }

        self.last_audio_samples = self.audio.step_frame();
        self.render();
    }

    /// Steps a Q*bert hop onto `(row, col)` and applies authentic level cube color rules.
    pub fn apply_qbert_cube_landing(&mut self, row: i32, col: i32) {
        let Some(idx) = cube_index(row, col) else {
            return;
        };
        let (two_steps, rev_mode, cur) = {
            let p = &self.players[self.active_player];
            (p.needs_two_steps(), p.revert_behavior(), p.cubes[idx])
        };

        let mut pts = 0u32;
        let mut reverted = false;
        let next_state = match cur {
            0 => {
                if two_steps {
                    pts = 15;
                    1
                } else {
                    pts = 25;
                    2
                }
            }
            1 => {
                pts = 25;
                2
            }
            _ => match rev_mode {
                0 => 2,
                1 => {
                    reverted = true;
                    1
                }
                _ => {
                    reverted = true;
                    0
                }
            },
        };

        if next_state != cur {
            self.players[self.active_player].cubes[idx] = next_state;
            self.audio.play_color_change(next_state, reverted);
            if pts > 0 {
                self.add_score(pts);
            }
        }

        if self.players[self.active_player].all_cubes_at_target() {
            let lv = self.players[self.active_player].level;
            let unused_discs = self.players[self.active_player]
                .discs
                .iter()
                .filter(|d| d.active)
                .count() as u32;
            for d in &mut self.players[self.active_player].discs {
                d.active = false;
            }
            let clear_bonus = 1_000 + lv.saturating_sub(1) * 250 + unused_discs * 50;
            self.add_score(clear_bonus);
            self.enemies.clear();
            self.state = GameState::RoundClear;
            self.state_timer = 90;
            self.audio.play_level_clear();
        }
    }

    fn update_playing(&mut self, inputs: &GameInputs) {
        let p2 = self.active_player == 1 && self.num_players == 2;
        let level = self.players[self.active_player].level;
        let q_hop_dur = (14u16).saturating_sub(level.min(5) as u16).max(9);

        // 1. Update Q*bert hop or accept new hop command
        if self.q_hop_frame > 0 {
            self.q_hop_frame -= 1;
            let t = 1.0 - (self.q_hop_frame as f32 / self.q_hop_duration.max(1) as f32);
            let arc = (t * std::f32::consts::PI).sin() * 11.0;
            self.q_x = self.q_from_x + (self.q_to_x - self.q_from_x) * t;
            self.q_y = self.q_from_y + (self.q_to_y - self.q_from_y) * t - arc;

            if self.q_hop_frame == 0 {
                // Landed! Check if on pyramid, on a flying disc, or off the edge!
                if cube_index(self.q_row, self.q_col).is_some() {
                    self.q_last_safe_row = self.q_row;
                    self.q_last_safe_col = self.q_col;
                    self.q_x = self.q_to_x;
                    self.q_y = self.q_to_y;
                    self.audio.play_qbert_hop();
                    self.apply_qbert_cube_landing(self.q_row, self.q_col);
                    if self.state == GameState::RoundClear {
                        return;
                    }
                } else if let Some(disc_idx) = self.find_matching_disc(self.q_row, self.q_col) {
                    let (dx, dy) = self.players[self.active_player].discs[disc_idx].screen_pos();
                    self.players[self.active_player].discs[disc_idx].active = false;
                    self.disc_bait = Some((self.q_row, self.q_col));
                    self.disc_start_x = dx;
                    self.disc_start_y = dy;
                    self.q_x = dx;
                    self.q_y = dy;
                    self.disc_timer = 52;
                    self.state = GameState::DiscRide;
                    self.audio.set_disc_ride(true);
                    return;
                } else {
                    // Fell off the pyramid!
                    self.q_fall_behind = self.q_row < self.q_last_safe_row;
                    self.q_fall_vy = 1.6;
                    self.state = GameState::PlayerFalling;
                    self.state_timer = 46;
                    self.audio.play_fall_off();
                    return;
                }
            }
        } else if let Some(dir) = Self::resolve_hop_dir(inputs, p2) {
            let (nr, nc) = dir.step(self.q_row, self.q_col);
            let (tx, ty) = cube_screen_center(nr, nc);
            self.q_facing = dir;
            self.q_from_x = self.q_x;
            self.q_from_y = self.q_y;
            self.q_to_x = tx as f32;
            self.q_to_y = ty as f32;
            self.q_row = nr;
            self.q_col = nc;
            self.q_hop_duration = q_hop_dur;
            self.q_hop_frame = q_hop_dur;
        }

        // 2. Enemy freeze timer (Green Ball bonus)
        if self.freeze_timer > 0 {
            self.freeze_timer -= 1;
        } else {
            self.spawn_and_update_enemies();
        }

        // 3. Check Q*bert <-> Enemy collisions
        self.check_collisions();
    }

    fn find_matching_disc(&self, nr: i32, nc: i32) -> Option<usize> {
        self.players[self.active_player]
            .discs
            .iter()
            .position(|d| d.active && d.trigger_coord() == (nr, nc))
    }

    fn update_disc_ride(&mut self) {
        // While Q*bert rides the Flying Disc up to the apex, Coily continues chasing the bait!
        self.update_coily_during_disc_ride();

        if self.disc_timer > 0 {
            self.disc_timer -= 1;
            let t = 1.0 - (self.disc_timer as f32 / 52.0);
            let (ax, ay) = cube_screen_center(0, 0);
            self.q_x = self.disc_start_x + (ax as f32 - self.disc_start_x) * t;
            self.q_y = self.disc_start_y + ((ay - 8) as f32 - self.disc_start_y) * t;
        } else {
            self.audio.set_disc_ride(false);
            self.place_qbert_at(0, 0);
            self.audio.play_qbert_hop();
            self.state = GameState::Playing;
            self.apply_qbert_cube_landing(0, 0);
        }
    }

    fn update_coily_during_disc_ride(&mut self) {
        let Some((bait_r, bait_c)) = self.disc_bait else {
            return;
        };
        let mut lured_coily = false;
        let mut play_boing = false;
        for e in &mut self.enemies {
            if !e.active || e.kind != EnemyKind::CoilySnake {
                continue;
            }
            if e.falling_off {
                e.y += 3.2;
                if e.y > HEIGHT as f32 + 24.0 {
                    e.active = false;
                }
                continue;
            }
            if e.hop_frame > 0 {
                e.hop_frame -= 1;
                let t = 1.0 - (e.hop_frame as f32 / e.hop_duration.max(1) as f32);
                let arc = (t * std::f32::consts::PI).sin() * 14.0;
                e.x = e.from_x + (e.to_x - e.from_x) * t;
                e.y = e.from_y + (e.to_y - e.from_y) * t - arc;
                if e.hop_frame == 0 && cube_index(e.row, e.col).is_none() {
                    e.falling_off = true;
                    lured_coily = true;
                }
            } else if e.pause_timer > 0 {
                e.pause_timer -= 1;
            } else {
                let dir = choose_coily_chase_dir(e.row, e.col, bait_r, bait_c);
                let (nr, nc) = dir.step(e.row, e.col);
                let (tx, ty) = cube_screen_center(nr, nc);
                e.facing = dir;
                e.from_x = e.x;
                e.from_y = e.y;
                e.to_x = tx as f32;
                e.to_y = ty as f32;
                e.row = nr;
                e.col = nc;
                e.hop_duration = 14;
                e.hop_frame = 14;
                e.pause_timer = 8;
                play_boing = true;
            }
        }
        if play_boing {
            self.audio.play_coily_boing();
        }
        if lured_coily {
            self.disc_bait = None;
            self.award_coily_lure_bonus();
        }
    }

    pub fn award_coily_lure_bonus(&mut self) {
        self.add_score(500);
        self.audio.play_coily_fall();
        self.popups.push(ScorePopup {
            x: 96,
            y: 36,
            text: "500".to_string(),
            timer: 55,
            color: MASTER_PALETTE[9],
        });
        // Classic arcade rule: luring Coily off the pyramid clears all other active enemies!
        for e in &mut self.enemies {
            if e.kind != EnemyKind::CoilySnake {
                e.active = false;
            }
        }
        self.spawn_timer = 90;
    }

    fn spawn_and_update_enemies(&mut self) {
        let level = self.players[self.active_player].level;
        let round = self.players[self.active_player].round;

        if self.spawn_timer > 0 {
            self.spawn_timer -= 1;
        } else {
            self.spawn_next_enemy(level, round);
            let base_cd = 105u16.saturating_sub((level * 8 + round * 4) as u16).max(48);
            self.spawn_timer = base_cd;
        }

        let mut lured_coily = false;
        let q_target = self.disc_bait.unwrap_or((self.q_row, self.q_col));

        for idx in 0..self.enemies.len() {
            if !self.enemies[idx].active {
                continue;
            }
            if self.enemies[idx].falling_off {
                self.enemies[idx].y += 3.2;
                if self.enemies[idx].y > HEIGHT as f32 + 24.0 {
                    self.enemies[idx].active = false;
                }
                continue;
            }

            if self.enemies[idx].hop_frame > 0 {
                self.enemies[idx].hop_frame -= 1;
                let dur = self.enemies[idx].hop_duration.max(1) as f32;
                let t = 1.0 - (self.enemies[idx].hop_frame as f32 / dur);
                let arc_h = if self.enemies[idx].kind == EnemyKind::CoilySnake {
                    14.0
                } else {
                    10.0
                };
                let arc = (t * std::f32::consts::PI).sin() * arc_h;
                self.enemies[idx].x =
                    self.enemies[idx].from_x + (self.enemies[idx].to_x - self.enemies[idx].from_x) * t;
                self.enemies[idx].y = self.enemies[idx].from_y
                    + (self.enemies[idx].to_y - self.enemies[idx].from_y) * t
                    - arc;

                if self.enemies[idx].hop_frame == 0 {
                    let er = self.enemies[idx].row;
                    let ec = self.enemies[idx].col;
                    let kind = self.enemies[idx].kind;
                    if let Some(cidx) = cube_index(er, ec) {
                        self.enemies[idx].x = self.enemies[idx].to_x;
                        self.enemies[idx].y = self.enemies[idx].to_y;
                        match kind {
                            EnemyKind::CoilyEgg => {
                                self.audio.play_ball_hop();
                                if er == PYRAMID_ROWS as i32 - 1 {
                                    // Hatch into Coily Snake!
                                    self.enemies[idx].kind = EnemyKind::CoilySnake;
                                    self.enemies[idx].pause_timer = 28;
                                }
                            }
                            EnemyKind::Slick | EnemyKind::Sam => {
                                self.audio.play_ball_hop();
                                let cur = self.players[self.active_player].cubes[cidx];
                                if cur > 0 {
                                    self.players[self.active_player].cubes[cidx] = cur - 1;
                                    self.audio.play_color_change(cur - 1, true);
                                }
                            }
                            EnemyKind::RedBall | EnemyKind::GreenBall => {
                                self.audio.play_ball_hop();
                            }
                            EnemyKind::Ugg | EnemyKind::Wrongway => {
                                self.audio.play_ugg_hop();
                            }
                            EnemyKind::CoilySnake => {}
                        }
                    } else {
                        // Stepped off the pyramid!
                        if kind == EnemyKind::CoilySnake {
                            self.enemies[idx].falling_off = true;
                            lured_coily = true;
                        } else {
                            self.enemies[idx].active = false;
                        }
                    }
                }
            } else if self.enemies[idx].pause_timer > 0 {
                self.enemies[idx].pause_timer -= 1;
            } else {
                let r = self.next_rand();
                let kind = self.enemies[idx].kind;
                let er = self.enemies[idx].row;
                let ec = self.enemies[idx].col;

                let (nr, nc, facing, sideways) = match kind {
                    EnemyKind::CoilySnake => {
                        let d = choose_coily_chase_dir(er, ec, q_target.0, q_target.1);
                        let (tr, tc) = d.step(er, ec);
                        self.audio.play_coily_boing();
                        (tr, tc, d, false)
                    }
                    EnemyKind::Ugg => {
                        // Hops Left (r, c-1) or UpLeft (r-1, c-1)
                        if (r & 1) == 0 {
                            (er, ec - 1, HopDir::UpLeft, true)
                        } else {
                            (er - 1, ec - 1, HopDir::UpLeft, false)
                        }
                    }
                    EnemyKind::Wrongway => {
                        // Hops Right (r, c+1) or UpRight (r-1, c)
                        if (r & 1) == 0 {
                            (er, ec + 1, HopDir::UpRight, true)
                        } else {
                            (er - 1, ec, HopDir::UpRight, false)
                        }
                    }
                    _ => {
                        let d = if (r & 1) == 0 {
                            HopDir::DownLeft
                        } else {
                            HopDir::DownRight
                        };
                        let (tr, tc) = d.step(er, ec);
                        (tr, tc, d, false)
                    }
                };

                let (tx, ty) = enemy_anchor_pos(kind, nr, nc);
                let dur = (17u16).saturating_sub(level.min(5) as u16).max(11);
                let pause = (18u16).saturating_sub(level.min(6) as u16 * 2).max(6);
                let e = &mut self.enemies[idx];
                e.facing = facing;
                e.sideways_flat = sideways;
                e.from_x = e.x;
                e.from_y = e.y;
                e.to_x = tx;
                e.to_y = ty;
                e.row = nr;
                e.col = nc;
                e.hop_duration = dur;
                e.hop_frame = dur;
                e.pause_timer = pause;
            }
        }

        if lured_coily {
            self.disc_bait = None;
            self.award_coily_lure_bonus();
        }
        self.enemies.retain(|e| e.active);
    }

    fn spawn_next_enemy(&mut self, level: u32, round: u32) {
        if self.enemies.len() >= 6 {
            return;
        }
        let has_coily = self
            .enemies
            .iter()
            .any(|e| e.active && matches!(e.kind, EnemyKind::CoilyEgg | EnemyKind::CoilySnake));
        let r = self.next_rand();
        self.spawn_seq = self.spawn_seq.wrapping_add(1);

        let kind = if !has_coily && (self.spawn_seq % 2 == 1) {
            EnemyKind::CoilyEgg
        } else if (level >= 2 || round >= 3) && (self.spawn_seq % 5 == 0) {
            if (r & 1) == 0 {
                EnemyKind::Ugg
            } else {
                EnemyKind::Wrongway
            }
        } else if (level >= 2 || round >= 2) && (self.spawn_seq % 6 == 0) {
            if (r & 1) == 0 {
                EnemyKind::Slick
            } else {
                EnemyKind::Sam
            }
        } else if self.spawn_seq % 7 == 0 {
            EnemyKind::GreenBall
        } else {
            EnemyKind::RedBall
        };

        let (sr, sc, facing) = match kind {
            EnemyKind::Ugg => (6, 6, HopDir::UpLeft),
            EnemyKind::Wrongway => (6, 0, HopDir::UpRight),
            _ => {
                let col = (r & 1) as i32;
                (1, col, if col == 0 { HopDir::DownLeft } else { HopDir::DownRight })
            }
        };
        let (ax, ay) = enemy_anchor_pos(kind, sr, sc);
        let drop_y = if matches!(kind, EnemyKind::Ugg | EnemyKind::Wrongway) {
            ay + 18.0
        } else {
            12.0
        };
        self.enemies.push(Enemy {
            kind,
            row: sr,
            col: sc,
            from_x: ax,
            from_y: drop_y,
            to_x: ax,
            to_y: ay,
            x: ax,
            y: drop_y,
            hop_frame: 14,
            hop_duration: 14,
            pause_timer: 14,
            facing,
            sideways_flat: false,
            falling_off: false,
            active: true,
        });
    }

    fn check_collisions(&mut self) {
        let mut hit_lethal = false;
        let mut caught_green: Option<(i32, i32)> = None;
        let mut caught_slick_sam: Option<(i32, i32)> = None;

        for e in &mut self.enemies {
            if !e.active || e.falling_off {
                continue;
            }
            let same_cube =
                self.q_hop_frame == 0 && e.hop_frame == 0 && e.row == self.q_row && e.col == self.q_col;
            let close_px = (self.q_x - e.x).abs() < 8.5 && (self.q_y - e.y).abs() < 8.5;
            if same_cube || close_px {
                match e.kind {
                    EnemyKind::GreenBall => {
                        e.active = false;
                        caught_green = Some((e.x as i32, e.y as i32));
                    }
                    EnemyKind::Slick | EnemyKind::Sam => {
                        e.active = false;
                        caught_slick_sam = Some((e.x as i32, e.y as i32));
                    }
                    _ => {
                        hit_lethal = true;
                        break;
                    }
                }
            }
        }

        if let Some((px, py)) = caught_green {
            self.add_score(100);
            self.freeze_timer = 240;
            self.audio.play_green_freeze();
            self.popups.push(ScorePopup {
                x: px - 8,
                y: py - 14,
                text: "100".to_string(),
                timer: 45,
                color: MASTER_PALETTE[10],
            });
        }

        if let Some((px, py)) = caught_slick_sam {
            self.add_score(300);
            self.audio.play_slick_sam_catch();
            self.popups.push(ScorePopup {
                x: px - 8,
                y: py - 14,
                text: "300".to_string(),
                timer: 45,
                color: MASTER_PALETTE[10],
            });
        }

        if hit_lethal {
            let seed = (self.frame_count as u32) ^ (self.next_rand() as u32);
            self.audio.play_swear(seed);
            self.state = GameState::PlayerSwearing;
            self.state_timer = 72;
        }
    }

    fn lose_life(&mut self, respawn_at_safe: bool) {
        self.players[self.active_player].lives -= 1;
        if self.num_players == 2 {
            let other = 1 - self.active_player;
            if self.players[other].lives > 0 {
                self.active_player = other;
            }
        }

        if self.players[self.active_player].lives <= 0 {
            let score = self.players[self.active_player].score;
            let qualifies = score > 0
                && (self.high_scores.len() < 5
                    || score > self.high_scores.last().map(|h| h.score).unwrap_or(0));
            if qualifies {
                self.hs_initials = ['A', 'A', 'A'];
                self.hs_cursor = 0;
                self.hs_cooldown = 12;
                self.state = GameState::HighScoreEntry;
            } else {
                self.state = GameState::GameOver;
                self.state_timer = 120;
            }
        } else {
            self.reset_round_actors(respawn_at_safe);
            self.state = GameState::Ready;
            self.state_timer = 50;
        }
    }

    fn advance_round(&mut self) {
        {
            let p = &mut self.players[self.active_player];
            if p.round < 4 {
                p.round += 1;
            } else {
                p.round = 1;
                p.level = (p.level + 1).min(9);
            }
            p.init_board();
        }
        self.reset_round_actors(false);
        self.state = GameState::Ready;
        self.state_timer = 60;
        self.audio.play_round_start();
    }

    fn update_high_score_entry(&mut self, inputs: &GameInputs) {
        if self.hs_cooldown > 0 {
            self.hs_cooldown -= 1;
            return;
        }
        let up = inputs.up || inputs.ur || inputs.ul;
        let down = inputs.down || inputs.dl || inputs.dr;
        let act = inputs.action || inputs.start1;
        let act_edge = act && !self.prev_hs_act;
        self.prev_hs_act = act;

        if up {
            let ch = &mut self.hs_initials[self.hs_cursor];
            *ch = if *ch == 'Z' { 'A' } else { ((*ch as u8) + 1) as char };
            self.hs_cooldown = 8;
        } else if down {
            let ch = &mut self.hs_initials[self.hs_cursor];
            *ch = if *ch == 'A' { 'Z' } else { ((*ch as u8) - 1) as char };
            self.hs_cooldown = 8;
        } else if act_edge {
            if self.hs_cursor < 2 {
                self.hs_cursor += 1;
                self.hs_cooldown = 10;
            } else {
                let p = &self.players[self.active_player];
                self.high_scores.push(HighScoreEntry {
                    initials: self.hs_initials,
                    score: p.score,
                    level: p.level,
                    round: p.round,
                });
                self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
                self.high_scores.truncate(5);
                if let Some(top) = self.high_scores.first() {
                    self.high_score = self.high_score.max(top.score);
                }
                self.state = GameState::GameOver;
                self.state_timer = 110;
            }
        }
    }

    // ==================== RENDERING ====================

    #[inline]
    fn put_px(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x < 0 || x >= WIDTH as i32 || y < 0 || y >= HEIGHT as i32 {
            return;
        }
        let idx = (y as usize * WIDTH + x as usize) * 4;
        self.framebuffer[idx] = rgb[0];
        self.framebuffer[idx + 1] = rgb[1];
        self.framebuffer[idx + 2] = rgb[2];
        self.framebuffer[idx + 3] = 255;
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: [u8; 3]) {
        for py in y.max(0)..(y + h).min(HEIGHT as i32) {
            for px in x.max(0)..(x + w).min(WIDTH as i32) {
                let idx = (py as usize * WIDTH + px as usize) * 4;
                self.framebuffer[idx] = rgb[0];
                self.framebuffer[idx + 1] = rgb[1];
                self.framebuffer[idx + 2] = rgb[2];
                self.framebuffer[idx + 3] = 255;
            }
        }
    }

    fn draw_bg_tile(&mut self, dx: i32, dy: i32, tile_idx: usize) {
        for ty in 0..8 {
            for tx in 0..8 {
                let ci = bg_tile_pixel(tile_idx, tx, ty) as usize;
                if ci != 0 {
                    self.put_px(dx + tx as i32, dy + ty as i32, MASTER_PALETTE[ci]);
                }
            }
        }
    }

    fn draw_sprite16(&mut self, dx: i32, dy: i32, sprite_idx: usize) {
        for sy in 0..16 {
            for sx in 0..16 {
                let ci = sprite_pixel(sprite_idx, sx, sy) as usize;
                if ci != 0 {
                    self.put_px(dx + sx as i32, dy + sy as i32, MASTER_PALETTE[ci]);
                }
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, rgb: [u8; 3]) {
        for (i, ch) in text.chars().enumerate() {
            let bx = x + (i as i32) * 8;
            for gy in 0..8 {
                for gx in 0..8 {
                    if font_glyph_pixel(ch, gx, gy) {
                        self.put_px(bx + gx as i32, y + gy as i32, rgb);
                    }
                }
            }
        }
    }

    fn draw_text_centered(&mut self, y: i32, text: &str, rgb: [u8; 3]) {
        let w = (text.chars().count() as i32) * 8;
        self.draw_text((WIDTH as i32 - w) / 2, y, text, rgb);
    }

    /// Draws a single isometric 3D cube centered at `(cx, cy)` on its top diamond face.
    fn draw_isometric_cube(&mut self, cx: i32, cy: i32, top_col: [u8; 3], scheme: &CubeColorScheme, scale_div: i32) {
        let hw = CUBE_HALF_W / scale_div; // 16 (or 8 for mini HUD cube)
        let hh = hw / 2;                  // 8  (or 4)
        let side_h = hw;                  // 16 (or 8)

        // 1. Top diamond face: |dx|/2 + |dy| <= hh
        for dy in -hh..=hh {
            let span = (hh - dy.abs()) * 2;
            for dx in -span..=span {
                let is_edge = dx.abs() >= span - 1 && dy.abs() == hh;
                let col = if is_edge { scheme.edge_tint } else { top_col };
                self.put_px(cx + dx, cy + dy, col);
            }
        }

        // 2. Left parallelogram face (x in cx - hw .. cx) & Right face (x in cx .. cx + hw)
        for dx in -hw..hw {
            let (top_edge_y, face_col) = if dx < 0 {
                // From (cx - hw, cy) down-right to (cx, cy + hh)
                (cy + (dx + hw) / 2, scheme.left_face)
            } else {
                // From (cx, cy + hh) up-right to (cx + hw, cy)
                (cy + hh - dx / 2, scheme.right_face)
            };
            for sy in 0..side_h {
                let py = top_edge_y + sy;
                let border = sy == 0 || sy == side_h - 1 || dx == -hw || dx == -1 || dx == 0 || dx == hw - 1;
                let col = if border && (dx == -1 || dx == 0 || sy == 0) {
                    scheme.edge_tint
                } else {
                    face_col
                };
                self.put_px(cx + dx, py, col);
            }
        }
    }

    pub fn render(&mut self) {
        self.framebuffer.fill(0);
        for a in (3..self.framebuffer.len()).step_by(4) {
            self.framebuffer[a] = 255;
        }

        if self.state == GameState::Attract {
            self.render_attract();
            return;
        }

        self.render_hud();

        // If Q*bert fell off an upper-back edge, draw Q*bert BEHIND the pyramid!
        if self.state == GameState::PlayerFalling && self.q_fall_behind {
            self.render_qbert();
        }

        self.render_pyramid();
        self.render_discs();
        self.render_enemies();

        if !(self.state == GameState::PlayerFalling && self.q_fall_behind) {
            self.render_qbert();
        }

        if self.state == GameState::PlayerSwearing {
            self.render_swear_bubble();
        }

        let popups = self.popups.clone();
        for pop in &popups {
            self.draw_text(pop.x, pop.y, &pop.text, pop.color);
        }

        match self.state {
            GameState::Ready => {
                let p_tag = if self.active_player == 0 {
                    "PLAYER 1 READY"
                } else {
                    "PLAYER 2 READY"
                };
                self.fill_rect(56, 122, 128, 14, [0, 0, 0]);
                self.draw_text_centered(125, p_tag, MASTER_PALETTE[9]);
            }
            GameState::GameOver => {
                self.fill_rect(72, 122, 96, 14, [0, 0, 0]);
                self.draw_text_centered(125, "GAME OVER", MASTER_PALETTE[7]);
            }
            GameState::HighScoreEntry => {
                self.render_high_score_entry();
            }
            _ => {}
        }
    }

    fn render_hud(&mut self) {
        let (score, lives, level, round, scheme) = {
            let p = &self.players[self.active_player];
            (p.score, p.lives, p.level, p.round, p.scheme())
        };
        let p_label = if self.active_player == 0 { "PLAYER 1" } else { "PLAYER 2" };
        self.draw_text(8, 4, p_label, MASTER_PALETTE[13]);
        self.draw_text(8, 14, &format!("{:06}", score), MASTER_PALETTE[9]);

        // "CHANGE TO" indicator with flashing arrows & mini target-colored cube
        self.draw_text(8, 26, "CHANGE TO", MASTER_PALETTE[4]);
        let flash = ((self.frame_count / 12) & 1) as i32;
        self.draw_bg_tile(10 + flash, 38, BG_ARROW_RIGHT);
        self.draw_isometric_cube(28, 40, scheme.top_target, &scheme, 2);
        self.draw_bg_tile(38 - flash, 38, BG_ARROW_LEFT);

        // Spare Q*bert life icons along left margin
        let spare = (lives - 1).clamp(0, 5);
        for i in 0..spare {
            let ly = 56 + i * 16;
            self.draw_bg_tile(10, ly, BG_LIFE_HEAD);
            self.draw_bg_tile(10, ly + 8, BG_LIFE_FEET);
        }

        // Top-right High Score, Level & Round, and Play Mode
        self.draw_text(152, 4, "HI SCORE", MASTER_PALETTE[3]);
        self.draw_text(160, 14, &format!("{:06}", self.high_score), MASTER_PALETTE[15]);
        self.draw_text(160, 26, &format!("LEVEL:{}", level), MASTER_PALETTE[10]);
        self.draw_text(160, 36, &format!("ROUND:{}", round), MASTER_PALETTE[2]);

        let mode = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CREDIT {:02}", self.credits)
        };
        self.draw_text_centered(245, &mode, MASTER_PALETTE[3]);
    }

    fn render_pyramid(&mut self) {
        let p = &self.players[self.active_player];
        let base_scheme = p.scheme();
        let scheme = if self.state == GameState::RoundClear {
            let cycle = ((self.frame_count / 4) as usize) % LEVEL_SCHEMES.len();
            LEVEL_SCHEMES[cycle]
        } else {
            base_scheme
        };
        let cubes = p.cubes;

        for row in 0..PYRAMID_ROWS as i32 {
            for col in 0..=row {
                let idx = cube_index(row, col).unwrap();
                let top_col = match cubes[idx] {
                    0 => scheme.top_initial,
                    1 => scheme.top_mid,
                    _ => scheme.top_target,
                };
                let (cx, cy) = cube_screen_center(row, col);
                self.draw_isometric_cube(cx, cy, top_col, &scheme, 1);
            }
        }
    }

    fn render_discs(&mut self) {
        let spin = ((self.frame_count / 4) as usize) & 3;
        let discs = self.players[self.active_player].discs.clone();
        for d in &discs {
            if d.active {
                let (dx, dy) = d.screen_pos();
                self.draw_sprite16(dx.round() as i32 - 8, dy.round() as i32 - 8, SP_DISC_BASE + spin);
            }
        }
        if self.state == GameState::DiscRide {
            self.draw_sprite16(
                self.q_x.round() as i32 - 8,
                self.q_y.round() as i32 + 2,
                SP_DISC_BASE + spin,
            );
        }
    }

    fn render_qbert(&mut self) {
        let hopping = self.q_hop_frame > 0 || self.state == GameState::PlayerFalling;
        let sp = match (self.q_facing, hopping) {
            (HopDir::DownRight, false) => SP_QBERT_DR_STAND,
            (HopDir::DownRight, true) => SP_QBERT_DR_HOP,
            (HopDir::DownLeft, false) => SP_QBERT_DL_STAND,
            (HopDir::DownLeft, true) => SP_QBERT_DL_HOP,
            (HopDir::UpLeft, false) => SP_QBERT_UL_STAND,
            (HopDir::UpLeft, true) => SP_QBERT_UL_HOP,
            (HopDir::UpRight, false) => SP_QBERT_UR_STAND,
            (HopDir::UpRight, true) => SP_QBERT_UR_HOP,
        };
        self.draw_sprite16(self.q_x.round() as i32 - 8, self.q_y.round() as i32 - 14, sp);
    }

    fn render_swear_bubble(&mut self) {
        let bx = (self.q_x.round() as i32 - 24).clamp(4, WIDTH as i32 - 52);
        let by = (self.q_y.round() as i32 - 44).max(4);
        self.draw_sprite16(bx, by, SP_SWEAR_TOP_L);
        self.draw_sprite16(bx + 16, by, SP_SWEAR_TOP_M);
        self.draw_sprite16(bx + 32, by, SP_SWEAR_TOP_R);
        self.draw_sprite16(bx, by + 16, SP_SWEAR_BOT_L);
        self.draw_sprite16(bx + 16, by + 16, SP_SWEAR_BOT_M);
        self.draw_sprite16(bx + 32, by + 16, SP_SWEAR_BOT_R);
    }

    fn render_enemies(&mut self) {
        let enemies = self.enemies.clone();
        let anim = ((self.frame_count / 5) as usize) & 3;
        for e in &enemies {
            if !e.active {
                continue;
            }
            let ex = e.x.round() as i32 - 8;
            let ey = e.y.round() as i32 - 14;
            let in_air = e.hop_frame > 0 || e.falling_off;

            match e.kind {
                EnemyKind::RedBall => {
                    let sp = if in_air { SP_RED_BALL_ROUND } else { SP_RED_BALL_SQUISH };
                    self.draw_sprite16(ex, ey, sp);
                }
                EnemyKind::GreenBall => {
                    let sp = if in_air { SP_GREEN_BALL_ROUND } else { SP_GREEN_BALL_SQUISH };
                    self.draw_sprite16(ex, ey, sp);
                }
                EnemyKind::CoilyEgg => {
                    let sp = if in_air { SP_EGG_ROUND } else { SP_EGG_SQUISH };
                    self.draw_sprite16(ex, ey, sp);
                }
                EnemyKind::CoilySnake => {
                    if in_air {
                        let (top, bot) = match e.facing {
                            HopDir::UpRight => (SP_COILY_UR_JUMP_TOP, SP_COILY_UR_JUMP_BOT),
                            HopDir::UpLeft => (SP_COILY_UL_JUMP_TOP, SP_COILY_UL_JUMP_BOT),
                            HopDir::DownRight => (SP_COILY_DR_JUMP_TOP, SP_COILY_DR_JUMP_BOT),
                            HopDir::DownLeft => (SP_COILY_DL_JUMP_TOP, SP_COILY_DL_JUMP_BOT),
                        };
                        self.draw_sprite16(ex, ey - 14, top);
                        self.draw_sprite16(ex, ey + 2, bot);
                    } else {
                        let coil = match e.facing {
                            HopDir::UpRight => SP_COILY_UR_COIL,
                            HopDir::UpLeft => SP_COILY_UL_COIL,
                            HopDir::DownRight => SP_COILY_DR_COIL,
                            HopDir::DownLeft => SP_COILY_DL_COIL,
                        };
                        self.draw_sprite16(ex, ey - 2, coil);
                    }
                }
                EnemyKind::Slick => {
                    let base = if e.facing == HopDir::DownLeft {
                        SP_SLICK_DL_BASE
                    } else {
                        SP_SLICK_DR_BASE
                    };
                    let f = if in_air { 1 + (anim & 1) } else { 0 };
                    self.draw_sprite16(ex, ey, base + f);
                }
                EnemyKind::Sam => {
                    let base = if e.facing == HopDir::DownLeft {
                        SP_SAM_DL_BASE
                    } else {
                        SP_SAM_DR_BASE
                    };
                    let f = if in_air { 1 + (anim & 1) } else { 0 };
                    self.draw_sprite16(ex, ey, base + f);
                }
                EnemyKind::Ugg => {
                    let base = if e.sideways_flat { SP_UGG_LEFT_BASE } else { SP_UGG_UL_BASE };
                    self.draw_sprite16(ex, ey + 4, base + anim);
                }
                EnemyKind::Wrongway => {
                    let base = if e.sideways_flat {
                        SP_WRONGWAY_RIGHT_BASE
                    } else {
                        SP_WRONGWAY_UR_BASE
                    };
                    self.draw_sprite16(ex, ey + 4, base + anim);
                }
            }
        }
    }

    fn render_attract(&mut self) {
        // Title / Attract screen — NO company name, copyright symbol, or year!
        let yellow = MASTER_PALETTE[9];
        let cyan = MASTER_PALETTE[3];
        let orange = MASTER_PALETTE[8];
        let purple = MASTER_PALETTE[13];
        let green = MASTER_PALETTE[10];
        let white = MASTER_PALETTE[15];

        // 6-sprite "Q*BERT" arcade marquee logo (96x16 centered at x=72)
        let logo = [
            SP_LOGO_Q,
            SP_LOGO_STAR,
            SP_LOGO_B,
            SP_LOGO_E,
            SP_LOGO_R,
            SP_LOGO_T,
        ];
        for (i, &sp) in logo.iter().enumerate() {
            self.draw_sprite16(72 + (i as i32) * 16, 10, sp);
        }

        // Animated 3-row mini pyramid showcase with Q*bert hopping!
        let scheme = &LEVEL_SCHEMES[((self.frame_count / 180) as usize) % LEVEL_SCHEMES.len()];
        let path: [(i32, i32, HopDir); 6] = [
            (0, 0, HopDir::DownLeft),
            (1, 0, HopDir::DownRight),
            (2, 1, HopDir::UpRight),
            (1, 1, HopDir::DownRight),
            (2, 2, HopDir::UpLeft),
            (1, 1, HopDir::UpLeft),
        ];
        let step_idx = ((self.frame_count / 24) as usize) % path.len();
        let sub_t = ((self.frame_count % 24) as f32) / 24.0;
        for r in 0..3 {
            for c in 0..=r {
                let cx = 120 + (c * 2 - r) * 16;
                let cy = 46 + r * 24;
                let lit = (r + c + step_idx as i32) % 2 == 0;
                let top = if lit { scheme.top_target } else { scheme.top_initial };
                self.draw_isometric_cube(cx, cy, top, scheme, 1);
            }
        }
        let spin = ((self.frame_count / 4) as usize) & 3;
        self.draw_sprite16(64, 54, SP_DISC_BASE + spin);
        self.draw_sprite16(160, 54, SP_DISC_BASE + spin);

        let (r0, c0, dir) = path[step_idx];
        let (r1, c1, _) = path[(step_idx + 1) % path.len()];
        let p0x = (120 + (c0 * 2 - r0) * 16) as f32;
        let p0y = (46 + r0 * 24) as f32;
        let p1x = (120 + (c1 * 2 - r1) * 16) as f32;
        let p1y = (46 + r1 * 24) as f32;
        let hopping = sub_t > 0.35;
        let ht = ((sub_t - 0.35) / 0.65).clamp(0.0, 1.0);
        let qx = p0x + (p1x - p0x) * ht;
        let qy = p0y + (p1y - p0y) * ht - (ht * std::f32::consts::PI).sin() * 9.0;
        let q_sp = match (dir, hopping) {
            (HopDir::DownLeft, false) => SP_QBERT_DL_STAND,
            (HopDir::DownLeft, true) => SP_QBERT_DL_HOP,
            (HopDir::DownRight, false) => SP_QBERT_DR_STAND,
            (HopDir::DownRight, true) => SP_QBERT_DR_HOP,
            (HopDir::UpLeft, false) => SP_QBERT_UL_STAND,
            (HopDir::UpLeft, true) => SP_QBERT_UL_HOP,
            (HopDir::UpRight, false) => SP_QBERT_UR_STAND,
            (HopDir::UpRight, true) => SP_QBERT_UR_HOP,
        };
        self.draw_sprite16(qx.round() as i32 - 8, qy.round() as i32 - 14, q_sp);

        // Cast & Points table
        self.draw_sprite16(18, 118, SP_COILY_DR_COIL);
        self.draw_text(40, 123, "COILY LURE   500 PTS", purple);

        self.draw_sprite16(18, 134, SP_SLICK_DR_BASE);
        self.draw_text(40, 139, "SLICK & SAM  300 PTS", green);

        self.draw_sprite16(18, 150, SP_GREEN_BALL_ROUND);
        self.draw_text(40, 155, "GREEN FREEZE 100 PTS", cyan);

        // Top 5 High Scores
        self.draw_text_centered(172, "TOP PYRAMID HOPPERS", orange);
        let entries: Vec<(String, u32, u32, u32)> = self
            .high_scores
            .iter()
            .take(5)
            .map(|e| (e.initials.iter().collect(), e.score, e.level, e.round))
            .collect();
        for (i, (init, sc, lv, rnd)) in entries.iter().enumerate() {
            let line = format!("{}. {} {:>6} L{}-{}", i + 1, init, sc, lv, rnd);
            self.draw_text(
                44,
                184 + (i as i32) * 9,
                &line,
                if i == 0 { yellow } else { white },
            );
        }

        let blink = (self.frame_count / 24) % 2 == 0;
        if blink {
            let prompt = if self.free_play || self.credits > 0 {
                "PRESS 1P OR 2P START"
            } else {
                "INSERT COIN"
            };
            self.draw_text_centered(233, prompt, yellow);
        }

        let mode = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CREDIT {:02}", self.credits)
        };
        self.draw_text_centered(245, &mode, cyan);
    }

    fn render_high_score_entry(&mut self) {
        self.fill_rect(24, 90, 192, 82, [8, 10, 22]);
        self.draw_text_centered(98, "NEW HIGH SCORE!", MASTER_PALETTE[9]);
        self.draw_text_centered(112, "ENTER INITIALS", MASTER_PALETTE[3]);
        for i in 0..3 {
            let x = 96 + (i as i32) * 20;
            let col = if i == self.hs_cursor {
                MASTER_PALETTE[8]
            } else {
                MASTER_PALETTE[15]
            };
            let s = self.hs_initials[i].to_string();
            self.draw_text(x, 132, &s, col);
            if i == self.hs_cursor && (self.frame_count / 10) % 2 == 0 {
                self.fill_rect(x, 142, 8, 2, MASTER_PALETTE[9]);
            }
        }
        self.draw_text_centered(156, "ACTION TO CONFIRM", MASTER_PALETTE[10]);
    }
}

impl Default for QbertGame {
    fn default() -> Self {
        Self::new(true)
    }
}

fn enemy_anchor_pos(kind: EnemyKind, row: i32, col: i32) -> (f32, f32) {
    let (cx, cy) = cube_screen_center(row, col);
    match kind {
        EnemyKind::Ugg => (cx as f32 + 7.0, cy as f32 + 12.0),
        EnemyKind::Wrongway => (cx as f32 - 7.0, cy as f32 + 12.0),
        _ => (cx as f32, cy as f32),
    }
}

fn choose_coily_chase_dir(er: i32, ec: i32, tr: i32, tc: i32) -> HopDir {
    // Compare screen-space proximity across the 4 diagonal hop options so Coily
    // genuinely pursues Q*bert (including leaping toward Q*bert's disc-bait spot!).
    let (tx, ty) = cube_screen_center(tr, tc);
    let dirs = [
        HopDir::UpLeft,
        HopDir::UpRight,
        HopDir::DownLeft,
        HopDir::DownRight,
    ];
    let allow_off_grid = cube_index(tr, tc).is_none();
    dirs.into_iter()
        .filter(|d| {
            let (nr, nc) = d.step(er, ec);
            allow_off_grid || cube_index(nr, nc).is_some()
        })
        .min_by_key(|d| {
            let (nr, nc) = d.step(er, ec);
            let (nx, ny) = cube_screen_center(nr, nc);
            (nx - tx).pow(2) + (ny - ty).pow(2)
        })
        .unwrap_or(HopDir::DownLeft)
}
