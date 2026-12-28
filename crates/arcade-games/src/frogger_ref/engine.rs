#![allow(dead_code)]
use super::assets::{MASTER_PALETTE, TILES_8X8};
use super::audio::{FroggerAudio, SAMPLES_PER_FRAME};

pub const WIDTH: usize = 224;
pub const HEIGHT: usize = 256;
pub const CELL: i32 = 16;

pub const BAY_XS: [f32; 5] = [12.0, 58.0, 104.0, 150.0, 196.0];
pub const START_X: f32 = 104.0;
pub const START_Y: f32 = 208.0; // Row 13 (13 * 16)
pub const MAX_TIME_FRAMES: i32 = 30 * 60; // 30 seconds per frog

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Attract,
    Ready,
    Playing,
    PlayerDying,
    StageClear,
    HighScoreEntry,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathKind {
    Squash,
    Splash,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub action: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_action: bool,
    pub coin1: bool,
    pub coin2: bool,
    pub start1: bool,
    pub start2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BayOccupant {
    Empty,
    Frog,
    Fly,
    Croc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    RaceCar1,
    Dozer,
    Sedan,
    RaceCar2,
    Truck,
}

#[derive(Clone, Debug)]
pub struct Vehicle {
    pub lane_row: i32,
    pub x: f32,
    pub width: f32,
    pub vx: f32,
    pub kind: VehicleKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformKind {
    Log,
    Turtle,
    Croc,
}

#[derive(Clone, Debug)]
pub struct Platform {
    pub lane_row: i32,
    pub x: f32,
    pub width: f32,
    pub vx: f32,
    pub kind: PlatformKind,
    pub diving: bool,
    pub dive_phase: u16, // 0..360
    pub has_lady_frog: bool,
}

#[derive(Clone, Debug)]
pub struct Snake {
    pub active: bool,
    pub row: i32,
    pub x: f32,
    pub vx: f32,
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
    pub round: u32,
}

#[derive(Clone, Debug)]
pub struct PlayerProgress {
    pub score: u32,
    pub lives: i32,
    pub round: u32,
    pub next_extra_life: u32,
    pub bays: [BayOccupant; 5],
    pub bay_event_timer: u16,
    pub vehicles: Vec<Vehicle>,
    pub platforms: Vec<Platform>,
    pub snake: Snake,
    pub otter_active: bool,
    pub otter_x: f32,
    pub otter_vx: f32,
}

pub struct FroggerGame {
    pub state: GameState,
    pub free_play: bool,
    pub credits: u32,
    pub num_players: usize,
    pub active_player: usize,
    pub high_score: u32,
    pub high_scores: Vec<HighScoreEntry>,
    pub hs_initials: [char; 3],
    pub hs_cursor: usize,

    pub players: [PlayerProgress; 2],
    pub frog_x: f32,
    pub frog_y: f32,
    pub frog_dir: Dir,
    pub hop_timer: u8,
    pub hop_start_x: f32,
    pub hop_start_y: f32,
    pub hop_end_x: f32,
    pub hop_end_y: f32,
    pub furthest_row: i32,
    pub carrying_lady: bool,
    pub time_left: i32,
    pub death_kind: DeathKind,
    pub popups: Vec<ScorePopup>,

    pub state_timer: u16,
    pub frame_count: u64,
    pub rng_state: u64,

    pub prev_up: bool,
    pub prev_down: bool,
    pub prev_left: bool,
    pub prev_right: bool,
    pub prev_action: bool,
    pub prev_coin1: bool,
    pub prev_coin2: bool,
    pub prev_start1: bool,
    pub prev_start2: bool,

    pub audio: FroggerAudio,
    pub last_audio_samples: Vec<f32>,
    pub framebuffer: [u8; WIDTH * HEIGHT * 4],
}

fn speed_scale(round: u32) -> f32 {
    1.0 + ((round.saturating_sub(1)).min(8) as f32) * 0.14
}

fn setup_round_entities(round: u32) -> (Vec<Vehicle>, Vec<Platform>, Snake) {
    let sp = speed_scale(round);
    let mut vehicles = Vec::new();
    let mut platforms = Vec::new();

    // Road lanes (rows 8..=12)
    // Row 12: Race Car 1 (Left)
    for i in 0..3 {
        vehicles.push(Vehicle {
            lane_row: 12,
            x: i as f32 * 78.0,
            width: 16.0,
            vx: -0.65 * sp,
            kind: VehicleKind::RaceCar1,
        });
    }
    // Row 11: Dozer (Right)
    for i in 0..3 {
        vehicles.push(Vehicle {
            lane_row: 11,
            x: i as f32 * 80.0 + 14.0,
            width: 16.0,
            vx: 0.55 * sp,
            kind: VehicleKind::Dozer,
        });
    }
    // Row 10: Pink Sedan (Left)
    for i in 0..3 {
        vehicles.push(Vehicle {
            lane_row: 10,
            x: i as f32 * 76.0 + 20.0,
            width: 16.0,
            vx: -0.82 * sp,
            kind: VehicleKind::Sedan,
        });
    }
    // Row 9: Fast Race Car 2 (Right)
    let rc2_count = if round >= 2 { 2 } else { 1 };
    for i in 0..rc2_count {
        vehicles.push(Vehicle {
            lane_row: 9,
            x: i as f32 * 116.0,
            width: 16.0,
            vx: 1.55 * sp,
            kind: VehicleKind::RaceCar2,
        });
    }
    // Row 8: 18-Wheeler Trucks (Left, 32px wide)
    for i in 0..2 {
        vehicles.push(Vehicle {
            lane_row: 8,
            x: i as f32 * 118.0 + 16.0,
            width: 32.0,
            vx: -0.62 * sp,
            kind: VehicleKind::Truck,
        });
    }

    // River lanes (rows 2..=6)
    // Row 6: Trios of Turtles (Left, 48px wide)
    for i in 0..3 {
        platforms.push(Platform {
            lane_row: 6,
            x: i as f32 * 82.0,
            width: 48.0,
            vx: -0.68 * sp,
            kind: PlatformKind::Turtle,
            diving: i == 0,
            dive_phase: (i as u16) * 90,
            has_lady_frog: false,
        });
    }
    // Row 5: Short Logs (Right, 48px wide)
    for i in 0..3 {
        platforms.push(Platform {
            lane_row: 5,
            x: i as f32 * 84.0 + 10.0,
            width: 48.0,
            vx: 0.56 * sp,
            kind: PlatformKind::Log,
            diving: false,
            dive_phase: 0,
            has_lady_frog: false,
        });
    }
    // Row 4: Long Logs (Right, 96px wide, carry Lady Frog!)
    for i in 0..2 {
        platforms.push(Platform {
            lane_row: 4,
            x: i as f32 * 136.0,
            width: 96.0,
            vx: 0.92 * sp,
            kind: PlatformKind::Log,
            diving: false,
            dive_phase: 0,
            has_lady_frog: i == 0,
        });
    }
    // Row 3: Pairs of Turtles (Left, 32px wide)
    for i in 0..4 {
        platforms.push(Platform {
            lane_row: 3,
            x: i as f32 * 64.0 + 8.0,
            width: 32.0,
            vx: -0.78 * sp,
            kind: PlatformKind::Turtle,
            diving: i == 1 || (round >= 3 && i == 3),
            dive_phase: (i as u16) * 70,
            has_lady_frog: false,
        });
    }
    // Row 2: Medium Logs & Crocodile (Right, 64px wide)
    for i in 0..3 {
        let is_croc = round >= 2 && i == 1;
        platforms.push(Platform {
            lane_row: 2,
            x: i as f32 * 86.0 + 4.0,
            width: 64.0,
            vx: 0.72 * sp,
            kind: if is_croc { PlatformKind::Croc } else { PlatformKind::Log },
            diving: false,
            dive_phase: (i as u16) * 60,
            has_lady_frog: false,
        });
    }

    let snake = Snake {
        active: round >= 2,
        row: 7,
        x: 40.0,
        vx: 0.60 * sp,
    };

    (vehicles, platforms, snake)
}

fn new_player_progress() -> PlayerProgress {
    let (vehicles, platforms, snake) = setup_round_entities(1);
    PlayerProgress {
        score: 0,
        lives: 3,
        round: 1,
        next_extra_life: 20_000,
        bays: [BayOccupant::Empty; 5],
        bay_event_timer: 180,
        vehicles,
        platforms,
        snake,
        otter_active: false,
        otter_x: 0.0,
        otter_vx: 0.9,
    }
}

impl FroggerGame {
    pub fn new(free_play: bool) -> Self {
        let high_scores = vec![
            HighScoreEntry { initials: ['F', 'R', 'G'], score: 12_000, round: 4 },
            HighScoreEntry { initials: ['K', 'O', 'N'], score: 9_500, round: 3 },
            HighScoreEntry { initials: ['H', 'O', 'P'], score: 7_200, round: 3 },
            HighScoreEntry { initials: ['L', 'O', 'G'], score: 5_000, round: 2 },
            HighScoreEntry { initials: ['R', 'I', 'V'], score: 3_200, round: 1 },
        ];
        let mut game = Self {
            state: GameState::Attract,
            free_play,
            credits: 0,
            num_players: 1,
            active_player: 0,
            high_score: high_scores[0].score,
            high_scores,
            hs_initials: ['A', 'A', 'A'],
            hs_cursor: 0,
            players: [new_player_progress(), new_player_progress()],
            frog_x: START_X,
            frog_y: START_Y,
            frog_dir: Dir::Up,
            hop_timer: 0,
            hop_start_x: START_X,
            hop_start_y: START_Y,
            hop_end_x: START_X,
            hop_end_y: START_Y,
            furthest_row: 13,
            carrying_lady: false,
            time_left: MAX_TIME_FRAMES,
            death_kind: DeathKind::Squash,
            popups: Vec::new(),
            state_timer: 0,
            frame_count: 0,
            rng_state: 0x1981_F806_9E81,
            prev_up: false,
            prev_down: false,
            prev_left: false,
            prev_right: false,
            prev_action: false,
            prev_coin1: false,
            prev_coin2: false,
            prev_start1: false,
            prev_start2: false,
            audio: FroggerAudio::new(),
            last_audio_samples: vec![0.0; SAMPLES_PER_FRAME],
            framebuffer: [0; WIDTH * HEIGHT * 4],
        };
        game.render();
        game
    }

    pub fn toggle_free_play(&mut self) -> bool {
        self.free_play = !self.free_play;
        self.free_play
    }

    pub fn active(&self) -> &PlayerProgress {
        &self.players[self.active_player]
    }

    pub fn active_mut(&mut self) -> &mut PlayerProgress {
        &mut self.players[self.active_player]
    }

    fn next_rand(&mut self) -> u64 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rng_state >> 16
    }

    fn add_score(&mut self, pts: u32) {
        let p = &mut self.players[self.active_player];
        p.score = p.score.saturating_add(pts);
        if p.score >= p.next_extra_life {
            p.lives += 1;
            p.next_extra_life = p.next_extra_life.saturating_add(20_000);
            self.audio.play_extra_life();
        }
        if p.score > self.high_score {
            self.high_score = p.score;
        }
    }

    fn reset_frog(&mut self) {
        self.frog_x = START_X;
        self.frog_y = START_Y;
        self.frog_dir = Dir::Up;
        self.hop_timer = 0;
        self.furthest_row = 13;
        self.carrying_lady = false;
        self.time_left = MAX_TIME_FRAMES;
    }

    fn start_game(&mut self, count: usize) {
        self.num_players = count.clamp(1, 2);
        self.active_player = 0;
        self.players = [new_player_progress(), new_player_progress()];
        self.popups.clear();
        self.reset_frog();
        self.state = GameState::Ready;
        self.state_timer = 100;
        self.audio.play_intro();
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count += 1;

        let coin_edge = (inputs.coin1 && !self.prev_coin1) || (inputs.coin2 && !self.prev_coin2);
        let start1_edge = inputs.start1 && !self.prev_start1;
        let start2_edge = inputs.start2 && !self.prev_start2;
        self.prev_coin1 = inputs.coin1;
        self.prev_coin2 = inputs.coin2;
        self.prev_start1 = inputs.start1;
        self.prev_start2 = inputs.start2;

        if coin_edge && !self.free_play {
            self.credits = (self.credits + 1).min(99);
            self.audio.play_coin();
        }

        let (u, d, l, r, act) = if self.active_player == 1 {
            (inputs.p2_up, inputs.p2_down, inputs.p2_left, inputs.p2_right, inputs.p2_action)
        } else {
            (inputs.up, inputs.down, inputs.left, inputs.right, inputs.action)
        };
        let u_edge = u && !self.prev_up;
        let d_edge = d && !self.prev_down;
        let l_edge = l && !self.prev_left;
        let r_edge = r && !self.prev_right;
        let act_edge = act && !self.prev_action;
        self.prev_up = u;
        self.prev_down = d;
        self.prev_left = l;
        self.prev_right = r;
        self.prev_action = act;

        match self.state {
            GameState::Attract => {
                // Keep traffic/water moving behind or during attract
                if start1_edge {
                    if self.free_play || self.credits >= 1 {
                        if !self.free_play {
                            self.credits -= 1;
                        }
                        self.start_game(1);
                    }
                } else if start2_edge {
                    if self.free_play || self.credits >= 2 {
                        if !self.free_play {
                            self.credits -= 2;
                        }
                        self.start_game(2);
                    }
                }
            }
            GameState::Ready => {
                self.update_world_entities();
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Playing;
                }
            }
            GameState::Playing => {
                self.update_playing(u_edge, d_edge, l_edge, r_edge);
            }
            GameState::PlayerDying => {
                self.update_world_entities();
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.finish_death();
                }
            }
            GameState::StageClear => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    let round = {
                        let p = &mut self.players[self.active_player];
                        p.round += 1;
                        p.bays = [BayOccupant::Empty; 5];
                        p.round
                    };
                    let (v, pl, sn) = setup_round_entities(round);
                    let p = &mut self.players[self.active_player];
                    p.vehicles = v;
                    p.platforms = pl;
                    p.snake = sn;
                    self.reset_frog();
                    self.state = GameState::Ready;
                    self.state_timer = 90;
                    self.audio.play_intro();
                }
            }
            GameState::HighScoreEntry => {
                if u_edge {
                    let ch = self.hs_initials[self.hs_cursor];
                    self.hs_initials[self.hs_cursor] = if ch == 'Z' { 'A' } else { ((ch as u8) + 1) as char };
                }
                if d_edge {
                    let ch = self.hs_initials[self.hs_cursor];
                    self.hs_initials[self.hs_cursor] = if ch == 'A' { 'Z' } else { ((ch as u8) - 1) as char };
                }
                if l_edge && self.hs_cursor > 0 {
                    self.hs_cursor -= 1;
                }
                if r_edge || act_edge {
                    if self.hs_cursor < 2 {
                        self.hs_cursor += 1;
                    } else {
                        self.record_high_score();
                        self.state = GameState::GameOver;
                        self.state_timer = 100;
                    }
                }
            }
            GameState::GameOver => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Attract;
                }
            }
        }

        let hurry = self.state == GameState::Playing && self.time_left < 8 * 60;
        let bgm = self.state == GameState::Playing;
        self.last_audio_samples = self.audio.step_frame(bgm, hurry);
        self.render();
    }

    fn update_world_entities(&mut self) {
        let p = &mut self.players[self.active_player];
        for v in &mut p.vehicles {
            v.x += v.vx;
            if v.vx > 0.0 && v.x > WIDTH as f32 + 12.0 {
                v.x = -v.width - 12.0;
            } else if v.vx < 0.0 && v.x < -v.width - 12.0 {
                v.x = WIDTH as f32 + 12.0;
            }
        }
        for pl in &mut p.platforms {
            pl.x += pl.vx;
            if pl.vx > 0.0 && pl.x > WIDTH as f32 + 12.0 {
                pl.x = -pl.width - 12.0;
            } else if pl.vx < 0.0 && pl.x < -pl.width - 12.0 {
                pl.x = WIDTH as f32 + 12.0;
            }
            if pl.diving || pl.kind == PlatformKind::Croc {
                pl.dive_phase = (pl.dive_phase + 1) % 360;
            }
        }
        if p.snake.active {
            p.snake.x += p.snake.vx;
            if p.snake.x < 8.0 {
                p.snake.x = 8.0;
                p.snake.vx = p.snake.vx.abs();
            } else if p.snake.x > WIDTH as f32 - 24.0 {
                p.snake.x = WIDTH as f32 - 24.0;
                p.snake.vx = -p.snake.vx.abs();
            }
        }

        // Cycle Fly / CrocHead inside empty home bays
        if p.bay_event_timer > 0 {
            p.bay_event_timer -= 1;
        } else {
            p.bay_event_timer = 150;
            for b in &mut p.bays {
                if matches!(*b, BayOccupant::Fly | BayOccupant::Croc) {
                    *b = BayOccupant::Empty;
                }
            }
            let empty_indices: Vec<usize> = p
                .bays
                .iter()
                .enumerate()
                .filter(|(_, b)| **b == BayOccupant::Empty)
                .map(|(i, _)| i)
                .collect();
            if !empty_indices.is_empty() {
                let r = self.next_rand();
                let target = empty_indices[(r as usize) % empty_indices.len()];
                let round = self.players[self.active_player].round;
                self.players[self.active_player].bays[target] =
                    if round >= 2 && (r % 3) == 0 {
                        BayOccupant::Croc
                    } else {
                        BayOccupant::Fly
                    };
            }
        }
    }

    fn update_playing(&mut self, u_edge: bool, d_edge: bool, l_edge: bool, r_edge: bool) {
        for pop in &mut self.popups {
            pop.timer = pop.timer.saturating_sub(1);
        }
        self.popups.retain(|p| p.timer > 0);

        self.update_world_entities();

        // Timer countdown
        if self.time_left > 0 {
            self.time_left -= 1;
            if self.time_left < 8 * 60 && (self.time_left % 30) == 0 {
                self.audio.play_time_warning();
            }
        } else {
            self.kill_frog(DeathKind::Squash);
            return;
        }

        // Handle discrete hopping
        if self.hop_timer > 0 {
            self.hop_timer -= 1;
            let t = (6 - self.hop_timer) as f32 / 6.0;
            self.frog_x = self.hop_start_x + (self.hop_end_x - self.hop_start_x) * t;
            self.frog_y = self.hop_start_y + (self.hop_end_y - self.hop_start_y) * t;
            if self.hop_timer == 0 {
                self.frog_x = self.hop_end_x;
                self.frog_y = self.hop_end_y;
                let row = (self.frog_y / CELL as f32).round() as i32;
                if row < self.furthest_row && row >= 2 {
                    self.furthest_row = row;
                    self.add_score(10);
                }
            }
        } else {
            let dir = if u_edge {
                Some(Dir::Up)
            } else if d_edge {
                Some(Dir::Down)
            } else if l_edge {
                Some(Dir::Left)
            } else if r_edge {
                Some(Dir::Right)
            } else {
                None
            };
            if let Some(d) = dir {
                let (dx, dy) = match d {
                    Dir::Up => (0.0, -16.0),
                    Dir::Down => (0.0, 16.0),
                    Dir::Left => (-16.0, 0.0),
                    Dir::Right => (16.0, 0.0),
                };
                let nx = (self.frog_x + dx).clamp(0.0, WIDTH as f32 - 16.0);
                let ny = (self.frog_y + dy).clamp(16.0, START_Y);
                if (nx - self.frog_x).abs() > 0.1 || (ny - self.frog_y).abs() > 0.1 {
                    self.frog_dir = d;
                    self.hop_start_x = self.frog_x;
                    self.hop_start_y = self.frog_y;
                    self.hop_end_x = nx;
                    self.hop_end_y = ny;
                    self.hop_timer = 6;
                    self.audio.play_hop();
                }
            }
        }

        // Only run hazards when landed (or road collisions anytime)
        let row = (self.frog_y / CELL as f32).round() as i32;

        // 1. Road collisions (rows 8..=12)
        if (8..=12).contains(&row) {
            let hit = self.players[self.active_player].vehicles.iter().any(|v| {
                v.lane_row == row
                    && self.frog_x + 13.0 > v.x + 2.0
                    && self.frog_x + 3.0 < v.x + v.width - 2.0
            });
            if hit {
                self.kill_frog(DeathKind::Squash);
                return;
            }
        }

        // 2. Snake on center median (row 7)
        {
            let sn = &self.players[self.active_player].snake;
            if sn.active && row == sn.row && (self.frog_x - sn.x).abs() < 12.0 {
                self.kill_frog(DeathKind::Squash);
                return;
            }
        }

        // 3. River rows (2..=6) when landed
        if (2..=6).contains(&row) && self.hop_timer == 0 {
            let mut rider_vx: Option<f32> = None;
            let mut died_jaws = false;
            let mut picked_lady = false;

            for pl in &mut self.players[self.active_player].platforms {
                if pl.lane_row != row {
                    continue;
                }
                let on_plat = self.frog_x + 11.0 >= pl.x && self.frog_x + 5.0 <= pl.x + pl.width;
                if !on_plat {
                    continue;
                }
                if pl.kind == PlatformKind::Turtle && pl.diving && pl.dive_phase >= 270 && pl.dive_phase < 335 {
                    continue; // Submerged turtle!
                }
                if pl.kind == PlatformKind::Croc && pl.dive_phase % 180 >= 120 {
                    // Open jaws on right end (`x + width - 16 .. x + width`) are lethal!
                    if self.frog_x + 11.0 >= pl.x + pl.width - 14.0 {
                        died_jaws = true;
                        break;
                    }
                }
                if pl.has_lady_frog && (self.frog_x - (pl.x + 24.0)).abs() < 18.0 {
                    pl.has_lady_frog = false;
                    picked_lady = true;
                }
                rider_vx = Some(pl.vx);
                break;
            }

            if died_jaws {
                self.kill_frog(DeathKind::Splash);
                return;
            }
            if picked_lady {
                self.carrying_lady = true;
                self.audio.play_bonus();
                self.popups.push(ScorePopup {
                    x: self.frog_x as i32,
                    y: self.frog_y as i32 - 8,
                    text: "LADY".into(),
                    timer: 40,
                    color: MASTER_PALETTE[23],
                });
            }

            if let Some(vx) = rider_vx {
                self.frog_x += vx;
                if self.frog_x < -4.0 || self.frog_x > WIDTH as f32 - 12.0 {
                    self.kill_frog(DeathKind::Splash);
                    return;
                }
            } else {
                self.kill_frog(DeathKind::Splash);
                return;
            }
        }

        // 4. Home Bays (row 1, y == 16)
        if row <= 1 && self.hop_timer == 0 {
            let mut matched_bay: Option<usize> = None;
            for (i, &bx) in BAY_XS.iter().enumerate() {
                if (self.frog_x - bx).abs() <= 11.0 {
                    matched_bay = Some(i);
                    break;
                }
            }
            if let Some(bi) = matched_bay {
                let occ = self.players[self.active_player].bays[bi];
                match occ {
                    BayOccupant::Empty | BayOccupant::Fly => {
                        self.players[self.active_player].bays[bi] = BayOccupant::Frog;
                        let mut pts = 50 + ((self.time_left / 30) as u32) * 10;
                        if occ == BayOccupant::Fly {
                            pts += 200;
                        }
                        if self.carrying_lady {
                            pts += 200;
                        }
                        self.add_score(pts);
                        self.popups.push(ScorePopup {
                            x: BAY_XS[bi] as i32 - 4,
                            y: 20,
                            text: pts.to_string(),
                            timer: 55,
                            color: MASTER_PALETTE[29],
                        });

                        let all_filled = self.players[self.active_player]
                            .bays
                            .iter()
                            .all(|&b| b == BayOccupant::Frog);
                        if all_filled {
                            self.add_score(1_000);
                            self.state = GameState::StageClear;
                            self.state_timer = 110;
                            self.audio.play_stage_clear();
                        } else {
                            self.audio.play_home();
                            self.reset_frog();
                        }
                    }
                    BayOccupant::Frog | BayOccupant::Croc => {
                        self.kill_frog(DeathKind::Splash);
                    }
                }
            } else {
                // Hit green bush hedge!
                self.kill_frog(DeathKind::Squash);
            }
        }
    }

    fn kill_frog(&mut self, kind: DeathKind) {
        if self.state != GameState::Playing {
            return;
        }
        self.death_kind = kind;
        self.state = GameState::PlayerDying;
        self.state_timer = 72;
        self.hop_timer = 0;
        match kind {
            DeathKind::Squash => self.audio.play_squash(),
            DeathKind::Splash => self.audio.play_splash(),
        }
    }

    fn finish_death(&mut self) {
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
                    || score > self.high_scores.last().map(|e| e.score).unwrap_or(0));
            if qualifies {
                self.hs_initials = ['A', 'A', 'A'];
                self.hs_cursor = 0;
                self.state = GameState::HighScoreEntry;
            } else {
                self.state = GameState::GameOver;
                self.state_timer = 100;
            }
        } else {
            self.reset_frog();
            self.state = GameState::Ready;
            self.state_timer = 65;
        }
    }

    fn record_high_score(&mut self) {
        let p = &self.players[self.active_player];
        self.high_scores.push(HighScoreEntry {
            initials: self.hs_initials,
            score: p.score,
            round: p.round,
        });
        self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
        self.high_scores.truncate(5);
        if let Some(top) = self.high_scores.first() {
            if top.score > self.high_score {
                self.high_score = top.score;
            }
        }
    }

    // ==================== RENDERING ====================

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

    fn draw_tile_pal(&mut self, dx: i32, dy: i32, tile_idx: usize, pal_group: usize, h_flip: bool, v_flip: bool) {
        let tile = &TILES_8X8[tile_idx & 0xff];
        let base = (pal_group & 7) * 4;
        for r in 0..8 {
            let sr = if v_flip { 7 - r } else { r };
            for c in 0..8 {
                let sc = if h_flip { 7 - c } else { c };
                let v = tile[sr * 8 + sc];
                if v != 0 {
                    let rgb = MASTER_PALETTE[base + v as usize];
                    self.put_px(dx + c as i32, dy + r as i32, rgb);
                }
            }
        }
    }

    fn draw_tile_solid(&mut self, dx: i32, dy: i32, tile_idx: usize, rgb: [u8; 3]) {
        let tile = &TILES_8X8[tile_idx & 0xff];
        for r in 0..8 {
            for c in 0..8 {
                if tile[r * 8 + c] != 0 {
                    self.put_px(dx + c as i32, dy + r as i32, rgb);
                }
            }
        }
    }

    /// Draw standard Frogger 16x16 quad sprite (`[2, 0 / 3, 1]` tile order).
    fn draw_sprite16(
        &mut self,
        dx: i32,
        dy: i32,
        base_tile: usize,
        pal_group: usize,
        h_flip: bool,
        v_flip: bool,
        rot90_cw: bool,
    ) {
        let q = [
            TILES_8X8[(base_tile + 2) & 0xff],
            TILES_8X8[base_tile & 0xff],
            TILES_8X8[(base_tile + 3) & 0xff],
            TILES_8X8[(base_tile + 1) & 0xff],
        ];
        let pbase = (pal_group & 7) * 4;
        for sy in 0..16 {
            let fy = if v_flip { 15 - sy } else { sy };
            for sx in 0..16 {
                let fx = if h_flip { 15 - sx } else { sx };
                let (rx, ry) = if rot90_cw { (15 - fy, fx) } else { (fx, fy) };
                let qi = (ry / 8) * 2 + (rx / 8);
                let v = q[qi][(ry % 8) * 8 + (rx % 8)];
                if v != 0 {
                    self.put_px(dx + sx as i32, dy + sy as i32, MASTER_PALETTE[pbase + v as usize]);
                }
            }
        }
    }

    fn draw_char(&mut self, x: i32, y: i32, ch: char, rgb: [u8; 3]) {
        let tile_idx = match ch {
            '0'..='9' => ch as usize - '0' as usize,
            'A'..='Z' => 0x11 + (ch as usize - 'A' as usize),
            'a'..='z' => 0x11 + (ch as usize - 'a' as usize),
            '-' => 0x2b,
            '.' => {
                self.fill_rect(x + 3, y + 5, 2, 2, rgb);
                return;
            }
            ':' => {
                self.fill_rect(x + 3, y + 2, 2, 2, rgb);
                self.fill_rect(x + 3, y + 5, 2, 2, rgb);
                return;
            }
            _ => return,
        };
        self.draw_tile_solid(x, y, tile_idx, rgb);
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, rgb: [u8; 3]) {
        for (i, ch) in text.chars().enumerate() {
            self.draw_char(x + (i as i32) * 8, y, ch, rgb);
        }
    }

    fn draw_text_centered(&mut self, y: i32, text: &str, rgb: [u8; 3]) {
        let w = (text.chars().count() as i32) * 8;
        self.draw_text((WIDTH as i32 - w) / 2, y, text, rgb);
    }

    fn render(&mut self) {
        self.framebuffer.fill(0);
        for i in (3..self.framebuffer.len()).step_by(4) {
            self.framebuffer[i] = 255;
        }

        self.render_top_hud();

        if self.state == GameState::Attract {
            self.render_attract();
            return;
        }

        // Playfield background bands:
        // Water (rows 1..=6, y=16..111): Authentic Konami 1981 Frogger deep navy (#000047)
        const WATER_NAVY: [u8; 3] = [0, 0, 71];
        self.fill_rect(0, 16, WIDTH as i32, 96, WATER_NAVY);
        // Hedge top wall + 5 open bays
        self.render_home_hedge_and_bays();
        // Safe medians (row 7 y=112..127 and row 13 y=208..223)
        self.render_median(112);
        self.render_median(208);

        self.render_vehicles();
        self.render_platforms();
        self.render_snake();
        self.render_frog();
        self.render_popups();
        self.render_bottom_hud();

        match self.state {
            GameState::Ready => {
                self.fill_rect(60, 110, 104, 20, [0, 0, 0]);
                let tag = if self.active_player == 0 { "PLAYER 1 READY" } else { "PLAYER 2 READY" };
                self.draw_text_centered(116, tag, MASTER_PALETTE[29]);
            }
            GameState::StageClear => {
                self.fill_rect(48, 110, 128, 20, [0, 0, 0]);
                self.draw_text_centered(116, "STAGE CLEAR!", MASTER_PALETTE[23]);
            }
            GameState::GameOver => {
                self.fill_rect(64, 112, 96, 18, [0, 0, 0]);
                self.draw_text_centered(117, "GAME OVER", MASTER_PALETTE[1]);
            }
            GameState::HighScoreEntry => {
                self.render_high_score_entry();
            }
            _ => {}
        }
    }

    fn render_top_hud(&mut self) {
        let white = MASTER_PALETTE[3];
        let red = MASTER_PALETTE[1];
        self.draw_text(16, 0, "1-UP", white);
        self.draw_text(80, 0, "HI-SCORE", white);
        self.draw_text(176, 0, "2-UP", white);

        let p1 = format!("{:05}", self.players[0].score);
        let hi = format!("{:05}", self.high_score);
        let p2 = if self.num_players == 2 {
            format!("{:05}", self.players[1].score)
        } else {
            "     ".to_string()
        };
        self.draw_text(16, 8, &p1, red);
        self.draw_text(92, 8, &hi, red);
        self.draw_text(172, 8, &p2, red);
    }

    fn render_home_hedge_and_bays(&mut self) {
        // Lush green hedge wall across y=16..31 with 5 blue home alcoves cut out
        for gx in (0..WIDTH as i32).step_by(8) {
            let in_bay = BAY_XS.iter().any(|&bx| gx + 6 > bx as i32 && gx < bx as i32 + 16);
            let idx = 0x40 + (((gx / 8) as usize) & 3);
            if !in_bay {
                self.fill_rect(gx, 16, 8, 16, [0, 72, 0]);
                self.draw_tile_pal(gx, 16, idx, 4, false, false);
                self.draw_tile_pal(gx, 24, idx + 4, 4, false, false);
            } else {
                // Top hedge rim above alcove (y=16..19), leaving y=18..31 blue alcove
                self.fill_rect(gx, 16, 8, 4, [0, 72, 0]);
                self.draw_tile_pal(gx, 16, idx, 4, false, false);
            }
        }

        let bays = self.players[self.active_player].bays;
        for (i, &bx) in BAY_XS.iter().enumerate() {
            let x = bx as i32;
            match bays[i] {
                BayOccupant::Empty => {}
                BayOccupant::Frog => {
                    self.draw_sprite16(x, 16, 0x6c, 6, false, false, false);
                }
                BayOccupant::Fly => {
                    self.draw_tile_pal(x + 4, 20, 0x4c, 5, false, false);
                }
                BayOccupant::Croc => {
                    self.draw_tile_pal(x, 20, 0xce, 5, false, false);
                    self.draw_tile_pal(x + 8, 20, 0xcf, 5, false, false);
                }
            }
        }
    }

    fn render_median(&mut self, y: i32) {
        let dark_navy = [0, 0, 71];
        let purple = MASTER_PALETTE[14];
        let magenta = [192, 32, 224];
        self.fill_rect(0, y, WIDTH as i32, 16, dark_navy);
        for x in (0..WIDTH as i32).step_by(8) {
            self.fill_rect(x + 1, y + 1, 6, 6, purple);
            self.fill_rect(x + 2, y + 2, 3, 2, magenta);
            self.fill_rect((x + 4) % WIDTH as i32, y + 9, 6, 6, purple);
            self.fill_rect((x + 5) % WIDTH as i32, y + 10, 3, 2, magenta);
        }
    }

    fn render_vehicles(&mut self) {
        let vehicles = self.players[self.active_player].vehicles.clone();
        for v in &vehicles {
            let vx = v.x.round() as i32;
            let vy = v.lane_row * CELL;
            let flip = v.vx < 0.0;
            match v.kind {
                VehicleKind::RaceCar1 => self.draw_sprite16(vx, vy, 0x50, 7, flip, false, false),
                VehicleKind::Dozer => self.draw_sprite16(vx, vy, 0xa4, 7, flip, false, false),
                VehicleKind::Sedan => self.draw_sprite16(vx, vy, 0x54, 5, flip, false, false),
                VehicleKind::RaceCar2 => self.draw_sprite16(vx, vy, 0xa0, 0, flip, false, false),
                VehicleKind::Truck => {
                    if flip {
                        self.draw_sprite16(vx, vy, 0x5c, 6, true, false, false);
                        self.draw_sprite16(vx + 16, vy, 0x58, 6, true, false, false);
                    } else {
                        self.draw_sprite16(vx, vy, 0x58, 6, false, false, false);
                        self.draw_sprite16(vx + 16, vy, 0x5c, 6, false, false, false);
                    }
                }
            }
        }
    }

    fn render_log_strip(&mut self, px: i32, py: i32, width: i32, pal: usize) {
        let cols = (width / 8).max(2);
        for c in 0..cols {
            let lx = px + c * 8;
            if c == 0 {
                self.draw_tile_pal(lx, py + 1, 0x48, pal, false, false);
                self.draw_tile_pal(lx, py + 8, 0x49, pal, false, false);
            } else if c + 1 == cols {
                self.draw_tile_pal(lx, py + 1, 0x48, pal, true, false);
                self.draw_tile_pal(lx, py + 8, 0x49, pal, true, false);
            } else {
                let mid_top = if c % 2 == 0 { 0x4a } else { 0x4b };
                let mid_bot = if c % 2 == 0 { 0x4b } else { 0x4a };
                self.draw_tile_pal(lx, py + 1, mid_top, pal, false, false);
                self.draw_tile_pal(lx, py + 8, mid_bot, pal, false, false);
            }
        }
    }

    fn render_platforms(&mut self) {
        let platforms = self.players[self.active_player].platforms.clone();
        for pl in &platforms {
            let px = pl.x.round() as i32;
            let py = pl.lane_row * CELL;
            match pl.kind {
                PlatformKind::Log => {
                    self.render_log_strip(px, py, pl.width as i32, 1);
                    if pl.has_lady_frog {
                        self.draw_sprite16(px + 24, py, 0x70, 2, false, false, false);
                    }
                }
                PlatformKind::Turtle => {
                    let count = (pl.width as i32 / 16).max(2);
                    if pl.diving && pl.dive_phase >= 270 && pl.dive_phase < 335 {
                        // Draw subtle water ripple rings instead of submerged turtle
                        for s in 0..count {
                            self.draw_tile_pal(px + s * 16 + 4, py + 4, 0x94, 0, false, false);
                        }
                    } else {
                        let sp = if pl.diving && pl.dive_phase >= 235 {
                            0x3c
                        } else if ((self.frame_count / 12) % 2) == 0 {
                            0x34
                        } else {
                            0x38
                        };
                        for s in 0..count {
                            self.draw_sprite16(px + s * 16, py, sp, 3, false, false, false);
                        }
                    }
                }
                PlatformKind::Croc => {
                    let jaws_open = (pl.dive_phase % 180) >= 120;
                    self.render_log_strip(px, py, 48, 4);
                    let head_base = if jaws_open { 0xcc } else { 0xc8 };
                    self.draw_sprite16(px + 48, py, head_base, 4, false, false, false);
                }
            }
        }
    }

    fn render_snake(&mut self) {
        let sn = self.players[self.active_player].snake.clone();
        if sn.active {
            let sp = if (self.frame_count / 10) % 2 == 0 { 0xd0 } else { 0xe0 };
            let flip = sn.vx < 0.0;
            self.draw_sprite16(sn.x.round() as i32, sn.row * CELL, sp, 5, flip, false, false);
        }
    }

    fn render_frog(&mut self) {
        let fx = self.frog_x.round() as i32;
        let fy = self.frog_y.round() as i32;

        if self.state == GameState::PlayerDying {
            let sp = match self.death_kind {
                DeathKind::Squash => 0xf0,
                DeathKind::Splash => {
                    let phase = (72 - self.state_timer.min(72)) / 18;
                    match phase {
                        0 => 0x84,
                        1 => 0x88,
                        2 => 0x8c,
                        _ => 0x90,
                    }
                }
            };
            self.draw_sprite16(fx, fy, sp, 6, false, false, false);
            return;
        }

        let pal = if self.carrying_lady && (self.frame_count / 6) % 2 == 0 {
            2
        } else {
            5
        };

        let (base, h_flip, v_flip) = match self.frog_dir {
            Dir::Up => (if self.hop_timer > 0 { 0x74 } else { 0x70 }, false, false),
            Dir::Down => (if self.hop_timer > 0 { 0x74 } else { 0x70 }, false, true),
            Dir::Left => (if self.hop_timer > 0 { 0x80 } else { 0x7c }, false, false),
            Dir::Right => (if self.hop_timer > 0 { 0x80 } else { 0x7c }, true, false),
        };
        self.draw_sprite16(fx, fy, base, pal, h_flip, v_flip, false);
    }

    fn render_popups(&mut self) {
        let pops = self.popups.clone();
        for pop in &pops {
            self.fill_rect(pop.x - 1, pop.y, (pop.text.len() as i32) * 8 + 2, 9, [0, 0, 0]);
            self.draw_text(pop.x, pop.y + 1, &pop.text, pop.color);
        }
    }

    fn render_bottom_hud(&mut self) {
        let lives_count = self.active().lives;
        let round = self.active().round;
        let lives = (lives_count - 1).clamp(0, 5);
        for i in 0..lives {
            // 10x10 mini Frog icon using sprites 0x72,0x70 / 0x73,0x71
            let ox = 6 + i * 12;
            let oy = 225;
            for sy in 0..10 {
                let fy = (sy * 16) / 10;
                for sx in 0..10 {
                    let fx = (sx * 16) / 10;
                    let q_idx = match (fy / 8, fx / 8) {
                        (0, 0) => 0x72,
                        (0, 1) => 0x70,
                        (1, 0) => 0x73,
                        _ => 0x71,
                    };
                    let v = TILES_8X8[q_idx][(fy % 8) * 8 + (fx % 8)];
                    if v != 0 {
                        self.put_px(ox + sx as i32, oy + sy as i32, MASTER_PALETTE[20 + v as usize]);
                    }
                }
            }
        }

        // TIME bar
        self.draw_text(184, 228, "TIME", MASTER_PALETTE[29]);
        let bar_max = 96;
        let frac = (self.time_left.max(0) as f32 / MAX_TIME_FRAMES as f32).clamp(0.0, 1.0);
        let fill_w = (bar_max as f32 * frac) as i32;
        let bar_col = if frac < 0.25 {
            MASTER_PALETTE[1]
        } else {
            MASTER_PALETTE[17]
        };
        self.fill_rect(82, 228, bar_max, 7, [28, 28, 36]);
        self.fill_rect(82 + (bar_max - fill_w), 228, fill_w, 7, bar_col);

        let tag = if self.free_play {
            format!("R{}  FREE PLAY", round)
        } else {
            format!("R{}  CREDIT {:02}", round, self.credits)
        };
        self.draw_text_centered(242, &tag, MASTER_PALETTE[20]);
    }

    fn render_attract(&mut self) {
        const WATER_NAVY: [u8; 3] = [0, 0, 71];
        let green = MASTER_PALETTE[21];
        let yellow = MASTER_PALETTE[29];
        let red = MASTER_PALETTE[1];
        let cyan = MASTER_PALETTE[19];
        let white = MASTER_PALETTE[3];

        // Authentic 4-phase Konami 1981 Frogger Attract Sequence (ZERO company/copyright/year!):
        // Phase 0 (0..260):    7 green frogs hop across & transform into giant "F R O G G E R"
        // Phase 1 (260..560):  "-POINT TABLE-" line-by-line reveal under "F R O G G E R"
        // Phase 2 (560..800):  "SCORE RANKING" Top 5 High Scores
        // Phase 3 (800..1160): Live animated highway & river attract demo
        let cycle = self.frame_count % 1160;

        if cycle >= 800 {
            // Phase 3: Live animated highway + river gameplay demo!
            let t = (cycle - 800) as i32;
            self.fill_rect(0, 16, WIDTH as i32, 96, WATER_NAVY);
            self.render_home_hedge_and_bays();
            self.render_median(112);
            self.render_median(208);

            // Animated traffic & logs
            for i in 0..3 {
                let cx = ((i * 78 - t) % 240 + 240) % 240 - 16;
                self.draw_sprite16(cx, 12 * CELL, 0x50, 7, true, false, false);
                let dx = ((i * 80 + t) % 240 + 240) % 240 - 16;
                self.draw_sprite16(dx, 11 * CELL, 0xa4, 7, false, false, false);
                let sx = ((i * 76 - (t * 5 / 4)) % 240 + 240) % 240 - 16;
                self.draw_sprite16(sx, 10 * CELL, 0x54, 5, true, false, false);
                let lx = ((i * 86 + t) % 272 + 272) % 272 - 48;
                self.render_log_strip(lx, 5 * CELL, 48, 1);
                let tx = ((i * 82 - t) % 272 + 272) % 272 - 48;
                for s in 0..3 {
                    self.draw_sprite16(tx + s * 16, 6 * CELL, if (t / 12) % 2 == 0 { 0x34 } else { 0x38 }, 3, false, false, false);
                }
            }
            for i in 0..2 {
                let tx = ((i * 118 - t) % 256 + 256) % 256 - 32;
                self.draw_sprite16(tx, 8 * CELL, 0x5c, 6, true, false, false);
                self.draw_sprite16(tx + 16, 8 * CELL, 0x58, 6, true, false, false);
                let lx = ((i * 136 + (t * 5 / 4)) % 300 + 300) % 300 - 96;
                self.render_log_strip(lx, 4 * CELL, 96, 1);
            }
            // Demo frog hopping up across the highway!
            let hop_step = (t / 28).min(8);
            let hop_sub = t % 28;
            let demo_y = 208 - hop_step * 16 - if hop_sub < 6 { (hop_sub * 16) / 6 } else { 0 };
            let frog_sp = if hop_sub < 6 { 0x74 } else { 0x70 };
            self.draw_sprite16(104, demo_y.max(48), frog_sp, 5, false, false, false);
        } else {
            // Classic Konami Frogger split backdrop: deep navy top half (y=16..127), black bottom half
            self.fill_rect(0, 16, WIDTH as i32, 112, WATER_NAVY);
            self.fill_rect(0, 128, WIDTH as i32, 128, [0, 0, 0]);

            let letters = ['F', 'R', 'O', 'G', 'G', 'E', 'R'];
            let slot_x = |i: usize| -> i32 { 34 + (i as i32) * 24 };

            if cycle < 180 {
                // 7 green frogs hop in one-by-one from the right and line up at y=68!
                for i in 0..7 {
                    let appear = (i as u64) * 20;
                    if cycle < appear {
                        continue;
                    }
                    let elapsed = (cycle - appear) as i32;
                    let target_x = slot_x(i);
                    let cur_x = (224 - elapsed * 4).max(target_x);
                    let hopping = cur_x > target_x && ((elapsed / 4) % 2 == 0);
                    let sp = if cur_x > target_x {
                        if hopping { 0x80 } else { 0x7c }
                    } else {
                        0x70
                    };
                    self.draw_sprite16(cur_x, 66, sp, 5, false, false, false);
                }
            } else {
                // Frogs transform letter-by-letter into giant 2x green "F R O G G E R"
                let revealed = if cycle < 250 {
                    (((cycle - 180) / 10) as usize).min(7)
                } else {
                    7
                };
                for (i, &ch) in letters.iter().enumerate() {
                    let sx = slot_x(i);
                    if i < revealed {
                        // Draw 2x scaled crisp ROM letter in bright Frogger green with magenta shadow
                        let tile_idx = 0x11 + (ch as usize - 'A' as usize);
                        let tile = &TILES_8X8[tile_idx];
                        for r in 0..8 {
                            for c in 0..8 {
                                if tile[r * 8 + c] != 0 {
                                    self.fill_rect(sx + (c as i32) * 2 + 1, 66 + (r as i32) * 2 + 1, 2, 2, [151, 0, 255]);
                                    self.fill_rect(sx + (c as i32) * 2, 66 + (r as i32) * 2, 2, 2, green);
                                }
                            }
                        }
                    } else {
                        self.draw_sprite16(sx, 66, 0x70, 5, false, false, false);
                    }
                }
            }

            if (260..560).contains(&cycle) {
                let p = cycle - 260;
                self.draw_text_centered(96, "-POINT TABLE-", white);
                if p >= 20 {
                    self.draw_text(24, 114, "10 PTS FOR EACH STEP", yellow);
                }
                if p >= 65 {
                    self.draw_text(24, 134, "50 PTS FOR EVERY FROG", yellow);
                    self.draw_text(24, 144, "ARRIVED HOME SAFELY", red);
                }
                if p >= 115 {
                    self.draw_text(16, 160, "1000 PTS BY SAVING FROGS", yellow);
                    self.draw_text(24, 170, "INTO FIVE HOMES", red);
                }
                if p >= 165 {
                    self.draw_text(24, 186, "PLUS BONUS", yellow);
                    self.draw_text(16, 196, "10 PTS X REMAINING SEC", red);
                }
            } else if (560..800).contains(&cycle) {
                self.draw_text_centered(98, "SCORE RANKING", yellow);
                let top5: Vec<(String, u32, u32)> = self
                    .high_scores
                    .iter()
                    .take(5)
                    .map(|e| (e.initials.iter().collect(), e.score, e.round))
                    .collect();
                for (i, (init, sc, rnd)) in top5.iter().enumerate() {
                    let line = format!("{}. {}  {:05}  R{}", i + 1, init, sc, rnd);
                    let col = match i {
                        0 => yellow,
                        1 => cyan,
                        2 => green,
                        _ => white,
                    };
                    self.draw_text(24, 134 + (i as i32) * 14, &line, col);
                }
            }
        }

        let blink = (self.frame_count / 24) % 2 == 0;
        let prompt = if self.free_play {
            "PRESS 1P OR 2P START"
        } else if self.credits == 0 {
            "INSERT COIN"
        } else {
            "PRESS 1P OR 2P START"
        };
        if blink {
            self.fill_rect(24, 222, 176, 11, [0, 0, 0]);
            self.draw_text_centered(224, prompt, cyan);
        }

        let mode = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CREDIT {:02}", self.credits)
        };
        self.fill_rect(56, 238, 112, 11, [0, 0, 0]);
        self.draw_text_centered(240, &mode, cyan);
    }

    fn render_high_score_entry(&mut self) {
        self.fill_rect(20, 88, 184, 84, [0, 0, 0]);
        self.draw_text_centered(96, "NEW HIGH SCORE!", MASTER_PALETTE[29]);
        self.draw_text_centered(110, "ENTER INITIALS", MASTER_PALETTE[20]);
        for i in 0..3 {
            let x = 88 + (i as i32) * 20;
            let col = if i == self.hs_cursor {
                MASTER_PALETTE[1]
            } else {
                MASTER_PALETTE[3]
            };
            self.draw_char(x, 130, self.hs_initials[i], col);
            if i == self.hs_cursor && (self.frame_count / 10) % 2 == 0 {
                self.fill_rect(x, 140, 8, 2, MASTER_PALETTE[29]);
            }
        }
        self.draw_text_centered(154, "ACTION TO CONFIRM", MASTER_PALETTE[3]);
    }
}

impl Default for FroggerGame {
    fn default() -> Self {
        Self::new(true)
    }
}
