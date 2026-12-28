#![allow(dead_code, unused_imports, clippy::all)]
use crate::galaxian_ref::assets::{MASTER_PALETTE, TILES_8X8};
use crate::galaxian_ref::audio::{GalaxianAudio, SAMPLES_PER_FRAME};

pub const WIDTH: usize = 224;
pub const HEIGHT: usize = 256;
pub const PLAYER_Y: f32 = 220.0;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub fire: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_fire: bool,
    pub coin1: bool,
    pub coin2: bool,
    pub start1: bool,
    pub start2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlienKind {
    Blue,
    Purple,
    Red,
    Flagship,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlienState {
    Formation,
    Peeling,
    Diving,
    Returning,
}

#[derive(Clone, Debug)]
pub struct Alien {
    pub id: usize,
    pub kind: AlienKind,
    pub form_col: usize,
    pub form_row: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub state: AlienState,
    pub dive_tick: u16,
    pub convoy_id: u32,
    pub alive: bool,
}

#[derive(Clone, Debug)]
pub struct EnemyShot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct Explosion {
    pub x: f32,
    pub y: f32,
    pub timer: u16,
    pub is_player: bool,
}

#[derive(Clone, Debug)]
pub struct ScoreSpritePopup {
    pub x: i32,
    pub y: i32,
    pub sprite_base: usize,
    pub timer: u16,
}

#[derive(Clone, Debug)]
pub struct Star {
    pub x: f32,
    pub y: f32,
    pub color: [u8; 3],
    pub phase: u8,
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
    pub aliens: Vec<Alien>,
    pub swarm_x: f32,
    pub swarm_dir: f32,
    pub dive_cd: u16,
    pub convoy_seq: u32,
}

fn form_xy(swarm_x: f32, col: usize, row: usize) -> (f32, f32) {
    let x = swarm_x + col as f32 * 16.0;
    let y = 32.0 + row as f32 * 14.0;
    (x, y)
}

fn create_formation() -> Vec<Alien> {
    let mut aliens = Vec::new();
    let mut id = 0;

    // Row 0: 2 Yellow Flagships (cols 3, 6)
    for col in [3, 6] {
        let (x, y) = form_xy(32.0, col, 0);
        aliens.push(Alien {
            id,
            kind: AlienKind::Flagship,
            form_col: col,
            form_row: 0,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            state: AlienState::Formation,
            dive_tick: 0,
            convoy_id: 0,
            alive: true,
        });
        id += 1;
    }
    // Row 1: 6 Red Commanders (cols 2..=7)
    for col in 2..=7 {
        let (x, y) = form_xy(32.0, col, 1);
        aliens.push(Alien {
            id,
            kind: AlienKind::Red,
            form_col: col,
            form_row: 1,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            state: AlienState::Formation,
            dive_tick: 0,
            convoy_id: 0,
            alive: true,
        });
        id += 1;
    }
    // Row 2: 8 Purple Aliens (cols 1..=8)
    for col in 1..=8 {
        let (x, y) = form_xy(32.0, col, 2);
        aliens.push(Alien {
            id,
            kind: AlienKind::Purple,
            form_col: col,
            form_row: 2,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            state: AlienState::Formation,
            dive_tick: 0,
            convoy_id: 0,
            alive: true,
        });
        id += 1;
    }
    // Rows 3..=5: 30 Blue Drones (cols 0..=9)
    for row in 3..=5 {
        for col in 0..10 {
            let (x, y) = form_xy(32.0, col, row);
            aliens.push(Alien {
                id,
                kind: AlienKind::Blue,
                form_col: col,
                form_row: row,
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                state: AlienState::Formation,
                dive_tick: 0,
                convoy_id: 0,
                alive: true,
            });
            id += 1;
        }
    }
    aliens
}

fn new_player_progress() -> PlayerProgress {
    PlayerProgress {
        score: 0,
        lives: 3,
        round: 1,
        next_extra_life: 7_000,
        aliens: create_formation(),
        swarm_x: 32.0,
        swarm_dir: 0.35,
        dive_cd: 65,
        convoy_seq: 1,
    }
}

pub struct GalaxianGame {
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
    pub player_x: f32,
    pub missile_active: bool,
    pub missile_x: f32,
    pub missile_y: f32,
    pub enemy_shots: Vec<EnemyShot>,
    pub explosions: Vec<Explosion>,
    pub bonus_popups: Vec<ScoreSpritePopup>,
    pub stars: Vec<Star>,

    pub state_timer: u16,
    pub attract_phase: u8,
    pub attract_timer: u16,
    pub frame_count: u64,
    pub rng_state: u64,

    pub prev_fire: bool,
    pub prev_coin1: bool,
    pub prev_coin2: bool,
    pub prev_start1: bool,
    pub prev_start2: bool,
    pub prev_hs_up: bool,
    pub prev_hs_down: bool,
    pub prev_hs_left: bool,
    pub prev_hs_right: bool,

    pub audio: GalaxianAudio,
    pub last_audio_samples: Vec<f32>,
    pub framebuffer: [u8; WIDTH * HEIGHT * 4],
}

impl GalaxianGame {
    pub fn new(free_play: bool) -> Self {
        let high_scores = vec![
            HighScoreEntry { initials: ['G', 'A', 'L'], score: 15_000, round: 5 },
            HighScoreEntry { initials: ['G', 'A', 'X'], score: 10_000, round: 4 },
            HighScoreEntry { initials: ['F', 'L', 'G'], score: 7_500, round: 3 },
            HighScoreEntry { initials: ['S', 'H', 'P'], score: 5_000, round: 2 },
            HighScoreEntry { initials: ['A', 'C', 'E'], score: 3_000, round: 1 },
        ];

        // Deterministic Galaxian multi-color twinkling starfield
        let mut rng = 0x1979_6A1A_0046_u64;
        let star_colors = [
            MASTER_PALETTE[3],  // white
            MASTER_PALETTE[9],  // blue
            MASTER_PALETTE[11], // yellow
            MASTER_PALETTE[23], // red
            MASTER_PALETTE[27], // cyan
            MASTER_PALETTE[31], // magenta
        ];
        let mut stars = Vec::with_capacity(48);
        for i in 0..48 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let x = ((rng >> 16) % WIDTH as u64) as f32;
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let y = ((rng >> 16) % HEIGHT as u64) as f32;
            stars.push(Star {
                x,
                y,
                color: star_colors[i % star_colors.len()],
                phase: (i * 5) as u8,
            });
        }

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
            player_x: (WIDTH as f32 - 16.0) * 0.5,
            missile_active: false,
            missile_x: 0.0,
            missile_y: 0.0,
            enemy_shots: Vec::new(),
            explosions: Vec::new(),
            bonus_popups: Vec::new(),
            stars,
            state_timer: 0,
            attract_phase: 0,
            attract_timer: 0,
            frame_count: 0,
            rng_state: 0x1979_6A1A_0046,
            prev_fire: false,
            prev_coin1: false,
            prev_coin2: false,
            prev_start1: false,
            prev_start2: false,
            prev_hs_up: false,
            prev_hs_down: false,
            prev_hs_left: false,
            prev_hs_right: false,
            audio: GalaxianAudio::new(),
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
            p.next_extra_life = p.next_extra_life.saturating_add(30_000);
            self.audio.play_extra_life();
        }
        if p.score > self.high_score {
            self.high_score = p.score;
        }
    }

    fn start_game(&mut self, count: usize) {
        self.num_players = count.clamp(1, 2);
        self.active_player = 0;
        self.players = [new_player_progress(), new_player_progress()];
        self.player_x = (WIDTH as f32 - 16.0) * 0.5;
        self.missile_active = false;
        self.enemy_shots.clear();
        self.explosions.clear();
        self.bonus_popups.clear();
        self.state = GameState::Ready;
        self.state_timer = 75;
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count += 1;

        for st in &mut self.stars {
            st.y += 0.42;
            if st.y >= HEIGHT as f32 {
                st.y -= HEIGHT as f32;
            }
        }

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

        let (u, d, l, r, fire) = if self.active_player == 1 {
            (inputs.p2_up, inputs.p2_down, inputs.p2_left, inputs.p2_right, inputs.p2_fire)
        } else {
            (inputs.up, inputs.down, inputs.left, inputs.right, inputs.fire)
        };
        let fire_edge = fire && !self.prev_fire;
        self.prev_fire = fire;

        match self.state {
            GameState::Attract => {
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
                } else {
                    self.step_attract();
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
                self.update_playing(l, r, fire_edge);
            }
            GameState::PlayerDying => {
                self.update_explosions();
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.finish_death();
                }
            }
            GameState::StageClear => {
                self.update_explosions();
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    let p = &mut self.players[self.active_player];
                    p.round += 1;
                    p.aliens = create_formation();
                    p.swarm_x = 32.0;
                    p.dive_cd = 50;
                    self.enemy_shots.clear();
                    self.missile_active = false;
                    self.state = GameState::Ready;
                    self.state_timer = 70;
                }
            }
            GameState::HighScoreEntry => {
                if u && !self.prev_hs_up {
                    let ch = self.hs_initials[self.hs_cursor];
                    self.hs_initials[self.hs_cursor] = if ch == 'Z' { 'A' } else { ((ch as u8) + 1) as char };
                }
                if d && !self.prev_hs_down {
                    let ch = self.hs_initials[self.hs_cursor];
                    self.hs_initials[self.hs_cursor] = if ch == 'A' { 'Z' } else { ((ch as u8) - 1) as char };
                }
                if l && !self.prev_hs_left && self.hs_cursor > 0 {
                    self.hs_cursor -= 1;
                }
                if (r && !self.prev_hs_right) || fire_edge {
                    if self.hs_cursor < 2 {
                        self.hs_cursor += 1;
                    } else {
                        self.record_high_score();
                        self.state = GameState::GameOver;
                        self.state_timer = 100;
                    }
                }
                self.prev_hs_up = u;
                self.prev_hs_down = d;
                self.prev_hs_left = l;
                self.prev_hs_right = r;
            }
            GameState::GameOver => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Attract;
                    self.attract_phase = 0;
                    self.attract_timer = 0;
                }
            }
        }

        let alive_count = self.players[self.active_player]
            .aliens
            .iter()
            .filter(|a| a.alive)
            .count();
        let ratio = alive_count as f32 / 46.0;
        self.last_audio_samples = self
            .audio
            .step_frame(self.state == GameState::Playing, ratio);
        self.render();
    }

    fn step_attract(&mut self) {
        self.attract_timer = self.attract_timer.wrapping_add(1);
        match self.attract_phase {
            0 => {
                // MAME Score Advance Table reveal
                if self.attract_timer >= 420 {
                    self.attract_phase = 1;
                    self.attract_timer = 0;
                    self.active_player = 0;
                    self.players[0] = new_player_progress();
                    self.players[0].dive_cd = 25;
                    self.player_x = (WIDTH as f32 - 16.0) * 0.5;
                    self.missile_active = false;
                    self.enemy_shots.clear();
                    self.explosions.clear();
                    self.bonus_popups.clear();
                }
            }
            1 => {
                // Live animated formation sway & diving alien attack demo (AI pilot, silent)
                let (demo_l, demo_r, demo_fire) = self.compute_demo_ai_inputs();
                let saved_muted = self.audio.muted;
                let saved_hi = self.high_score;
                self.audio.muted = true;
                self.update_playing(demo_l, demo_r, demo_fire);
                self.audio.stop_all();
                self.audio.muted = saved_muted;
                self.high_score = saved_hi;
                if self.attract_timer >= 480 || self.state != GameState::Attract {
                    self.state = GameState::Attract;
                    self.attract_phase = 2;
                    self.attract_timer = 0;
                    self.players[0] = new_player_progress();
                    self.missile_active = false;
                    self.enemy_shots.clear();
                    self.explosions.clear();
                    self.bonus_popups.clear();
                }
            }
            _ => {
                // High Scores screen
                if self.attract_timer >= 280 {
                    self.attract_phase = 0;
                    self.attract_timer = 0;
                }
            }
        }
    }

    fn compute_demo_ai_inputs(&self) -> (bool, bool, bool) {
        let px = self.player_x + 8.0;
        // Dodge nearest incoming enemy shot first
        for s in &self.enemy_shots {
            if s.y > 140.0 && (s.x - px).abs() < 18.0 {
                return if s.x < px { (false, true, false) } else { (true, false, false) };
            }
        }
        // Track nearest diving alien, or center of formation
        let mut target_x = 112.0_f32;
        let mut best_y = -1.0_f32;
        for a in &self.players[0].aliens {
            if a.alive && a.state != AlienState::Formation && a.y > best_y {
                best_y = a.y;
                target_x = a.x + 8.0;
            }
        }
        if best_y < 0.0 {
            if let Some(a) = self.players[0].aliens.iter().find(|a| a.alive) {
                target_x = a.x + 8.0;
            }
        }
        let l = px > target_x + 4.0;
        let r = px < target_x - 4.0;
        let fire = !self.missile_active && ((self.frame_count % 14) == 0);
        (l, r, fire)
    }

    fn update_explosions(&mut self) {
        for ex in &mut self.explosions {
            ex.timer = ex.timer.saturating_sub(1);
        }
        self.explosions.retain(|e| e.timer > 0);
        for pop in &mut self.bonus_popups {
            pop.timer = pop.timer.saturating_sub(1);
        }
        self.bonus_popups.retain(|p| p.timer > 0);
    }

    fn update_playing(&mut self, left: bool, right: bool, fire_edge: bool) {
        self.update_explosions();

        // 1. Player Galaxip movement & fire
        let speed = 1.9_f32;
        if left && !right {
            self.player_x = (self.player_x - speed).max(8.0);
        } else if right && !left {
            self.player_x = (self.player_x + speed).min(WIDTH as f32 - 24.0);
        }

        if fire_edge && !self.missile_active {
            self.missile_active = true;
            self.missile_x = self.player_x + 7.5;
            self.missile_y = PLAYER_Y - 4.0;
            self.audio.play_fire();
        }

        if self.missile_active {
            self.missile_y -= 5.2;
            if self.missile_y < 14.0 {
                self.missile_active = false;
            }
        }

        // 2. Formation sway & alien dive launching
        let (round, swarm_x, dive_cd) = {
            let p = &mut self.players[self.active_player];
            p.swarm_x += p.swarm_dir;
            if p.swarm_x <= 8.0 {
                p.swarm_x = 8.0;
                p.swarm_dir = p.swarm_dir.abs();
            } else if p.swarm_x >= 56.0 {
                p.swarm_x = 56.0;
                p.swarm_dir = -p.swarm_dir.abs();
            }
            (p.round, p.swarm_x, p.dive_cd)
        };

        let active_divers = self.players[self.active_player]
            .aliens
            .iter()
            .filter(|a| a.alive && a.state != AlienState::Formation)
            .count();
        let max_divers = (2 + (round as usize / 2)).min(6);

        if dive_cd > 0 {
            self.players[self.active_player].dive_cd -= 1;
        } else if active_divers < max_divers {
            self.launch_attacker();
            let cd = 70_u16.saturating_sub((round as u16).saturating_mul(6)).max(24);
            self.players[self.active_player].dive_cd = cd;
        }

        // 3. Move aliens & shoot enemy missiles
        let mut launch_shots: Vec<(f32, f32, f32, f32)> = Vec::new();
        let px = self.player_x;
        let len = self.players[self.active_player].aliens.len();
        let mut hit_player = false;
        let mut hit_alien: Option<(usize, u32, Option<usize>)> = None;
        let shot_freq = (65_u64.saturating_sub((round as u64) * 5)).max(22);

        for i in 0..len {
            let rand_v = self.next_rand();
            let mut a = self.players[self.active_player].aliens[i].clone();
            if !a.alive {
                continue;
            }

            match a.state {
                AlienState::Formation => {
                    let (fx, fy) = form_xy(swarm_x, a.form_col, a.form_row);
                    a.x = fx;
                    a.y = fy;
                }
                AlienState::Peeling => {
                    a.dive_tick += 1;
                    let side = if a.form_col < 5 { -1.0 } else { 1.0 };
                    a.x += side * 0.9;
                    a.y -= 0.7;
                    if a.dive_tick >= 16 {
                        a.state = AlienState::Diving;
                        a.vx = ((px - a.x) * 0.015).clamp(-1.4, 1.4);
                        a.vy = 1.65 + (round.min(8) as f32) * 0.10;
                    }
                }
                AlienState::Diving => {
                    a.dive_tick += 1;
                    let target_vx = ((px - a.x) * 0.018).clamp(-1.6, 1.6);
                    a.vx += (target_vx - a.vx) * 0.04;
                    a.x += a.vx;
                    a.y += a.vy;

                    if (rand_v % shot_freq) == 0 && a.y > 40.0 && a.y < 185.0 {
                        let svx = ((px - a.x) * 0.014).clamp(-0.9, 0.9);
                        launch_shots.push((a.x + 8.0, a.y + 12.0, svx, 2.1 + (round.min(6) as f32) * 0.12));
                    }

                    if a.y > HEIGHT as f32 + 8.0 {
                        a.y = -14.0;
                        a.state = AlienState::Returning;
                    }
                }
                AlienState::Returning => {
                    let (fx, fy) = form_xy(swarm_x, a.form_col, a.form_row);
                    let dx = fx - a.x;
                    let dy = fy - a.y;
                    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                    let ret_spd = 2.0;
                    if dist <= 3.0 {
                        a.x = fx;
                        a.y = fy;
                        a.state = AlienState::Formation;
                        a.dive_tick = 0;
                    } else {
                        a.x += (dx / dist) * ret_spd;
                        a.y += (dy / dist) * ret_spd;
                    }
                }
            }

            // Player missile vs alien hit check
            if self.missile_active
                && hit_alien.is_none()
                && (self.missile_x - (a.x + 8.0)).abs() < 8.5
                && (self.missile_y - (a.y + 8.0)).abs() < 8.5
            {
                let mut sprite_popup = None;
                let pts = match a.kind {
                    AlienKind::Blue => {
                        if a.state == AlienState::Formation { 30 } else { 60 }
                    }
                    AlienKind::Purple => {
                        if a.state == AlienState::Formation { 40 } else { 80 }
                    }
                    AlienKind::Red => {
                        if a.state == AlienState::Formation { 50 } else { 100 }
                    }
                    AlienKind::Flagship => {
                        if a.state == AlienState::Formation {
                            60
                        } else {
                            // Check remaining convoy Red escorts
                            let escorts_alive = self.players[self.active_player]
                                .aliens
                                .iter()
                                .filter(|o| o.alive && o.kind == AlienKind::Red && o.convoy_id == a.convoy_id && a.convoy_id > 0)
                                .count();
                            match escorts_alive {
                                0 if a.convoy_id > 0 => {
                                    sprite_popup = Some(0x8c); // 800
                                    800
                                }
                                2 => {
                                    sprite_popup = Some(0x88); // 300
                                    300
                                }
                                1 => {
                                    sprite_popup = Some(0x84); // 200
                                    200
                                }
                                _ => {
                                    sprite_popup = Some(0x80); // 150
                                    150
                                }
                            }
                        }
                    }
                };
                hit_alien = Some((i, pts, sprite_popup));
            }

            // Diving alien collision with Galaxip
            if a.alive && (a.x - px).abs() < 11.0 && (a.y - PLAYER_Y).abs() < 11.0 {
                a.alive = false;
                hit_player = true;
            }

            self.players[self.active_player].aliens[i] = a;
        }

        for (sx, sy, svx, svy) in launch_shots {
            if self.enemy_shots.len() < 8 {
                self.enemy_shots.push(EnemyShot { x: sx, y: sy, vx: svx, vy: svy, active: true });
            }
        }

        if let Some((idx, pts, popup)) = hit_alien {
            self.missile_active = false;
            let (ex, ey) = {
                let a = &mut self.players[self.active_player].aliens[idx];
                a.alive = false;
                (a.x, a.y)
            };
            self.explosions.push(Explosion { x: ex, y: ey, timer: 20, is_player: false });
            if let Some(sp) = popup {
                self.bonus_popups.push(ScoreSpritePopup {
                    x: ex as i32,
                    y: ey as i32,
                    sprite_base: sp,
                    timer: 45,
                });
                self.audio.play_flagship_bonus();
            } else {
                self.audio.play_alien_hit();
            }
            self.add_score(pts);
        }

        // 4. Move enemy shots
        for s in &mut self.enemy_shots {
            if !s.active {
                continue;
            }
            s.x += s.vx;
            s.y += s.vy;
            if s.y > HEIGHT as f32 || s.x < 0.0 || s.x > WIDTH as f32 {
                s.active = false;
                continue;
            }
            if (s.x - (px + 8.0)).abs() < 7.0 && (s.y - (PLAYER_Y + 8.0)).abs() < 7.0 {
                s.active = false;
                hit_player = true;
            }
        }
        self.enemy_shots.retain(|s| s.active);

        if hit_player {
            self.kill_player();
            return;
        }

        // 5. Check Stage Clear
        let any_alive = self.players[self.active_player].aliens.iter().any(|a| a.alive);
        if !any_alive {
            self.state = GameState::StageClear;
            self.state_timer = 75;
        }
    }

    fn launch_attacker(&mut self) {
        let p = &self.players[self.active_player];
        let mut candidates: Vec<usize> = p
            .aliens
            .iter()
            .enumerate()
            .filter(|(_, a)| a.alive && a.state == AlienState::Formation)
            .map(|(i, _)| i)
            .collect();
        if candidates.is_empty() {
            return;
        }
        // Prefer outer edges or Flagships
        candidates.sort_by_key(|&i| {
            let a = &p.aliens[i];
            let edge_score = (a.form_col as i32 - 4).abs();
            -(edge_score * 2 + if a.kind == AlienKind::Flagship { 10 } else { 0 })
        });
        let pick_pool = candidates.len().min(6);
        let r = (self.next_rand() as usize) % pick_pool;
        let idx = candidates[r];

        let is_flagship = self.players[self.active_player].aliens[idx].kind == AlienKind::Flagship;
        let fcol = self.players[self.active_player].aliens[idx].form_col;

        if is_flagship {
            let cid = {
                let p = &mut self.players[self.active_player];
                p.convoy_seq += 1;
                p.convoy_seq
            };
            let mut escorts = Vec::new();
            for (ei, o) in self.players[self.active_player].aliens.iter().enumerate() {
                if o.alive
                    && o.kind == AlienKind::Red
                    && o.state == AlienState::Formation
                    && (o.form_col as i32 - fcol as i32).abs() <= 1
                {
                    escorts.push(ei);
                }
            }
            escorts.truncate(2);
            let p = &mut self.players[self.active_player];
            p.aliens[idx].state = AlienState::Peeling;
            p.aliens[idx].dive_tick = 0;
            p.aliens[idx].convoy_id = cid;
            for ei in escorts {
                p.aliens[ei].state = AlienState::Peeling;
                p.aliens[ei].dive_tick = 0;
                p.aliens[ei].convoy_id = cid;
            }
        } else {
            let a = &mut self.players[self.active_player].aliens[idx];
            a.state = AlienState::Peeling;
            a.dive_tick = 0;
        }
        self.audio.play_dive();
    }

    fn kill_player(&mut self) {
        if self.state != GameState::Playing {
            return;
        }
        self.state = GameState::PlayerDying;
        self.state_timer = 85;
        self.missile_active = false;
        self.enemy_shots.clear();
        self.explosions.push(Explosion {
            x: self.player_x,
            y: PLAYER_Y,
            timer: 44,
            is_player: true,
        });
        self.audio.play_player_death();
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
            // Reset any diving aliens smoothly back to formation
            let swarm_x = self.players[self.active_player].swarm_x;
            for a in &mut self.players[self.active_player].aliens {
                if a.alive {
                    let (fx, fy) = form_xy(swarm_x, a.form_col, a.form_row);
                    a.x = fx;
                    a.y = fy;
                    a.state = AlienState::Formation;
                    a.dive_tick = 0;
                }
            }
            self.player_x = (WIDTH as f32 - 16.0) * 0.5;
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

    fn draw_sprite16_cols(
        &mut self,
        dx: i32,
        dy: i32,
        base_tile: usize,
        cols: [[u8; 3]; 3],
        h_flip: bool,
        v_flip: bool,
    ) {
        let q = [
            TILES_8X8[(base_tile + 2) & 0xff],
            TILES_8X8[base_tile & 0xff],
            TILES_8X8[(base_tile + 3) & 0xff],
            TILES_8X8[(base_tile + 1) & 0xff],
        ];
        for sy in 0..16 {
            let fy = if v_flip { 15 - sy } else { sy };
            for sx in 0..16 {
                let fx = if h_flip { 15 - sx } else { sx };
                let qi = (fy / 8) * 2 + (fx / 8);
                let v = q[qi][(fy % 8) * 8 + (fx % 8)];
                if v != 0 {
                    self.put_px(dx + sx as i32, dy + sy as i32, cols[(v - 1) as usize]);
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
            '/' => {
                for s in 0..6 {
                    self.put_px(x + 5 - s, y + 1 + s, rgb);
                }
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

    fn alien_colors(kind: AlienKind) -> [[u8; 3]; 3] {
        match kind {
            // Blue Swarm: Blue body, Red legs/wings, Yellow eyes (Pal 2)
            AlienKind::Blue => [MASTER_PALETTE[9], MASTER_PALETTE[10], MASTER_PALETTE[11]],
            // Purple Swarm: Purple body, Cyan/Blue highlights, Red eyes
            AlienKind::Purple => [MASTER_PALETTE[14], MASTER_PALETTE[27], MASTER_PALETTE[15]],
            // Red Commander: Red body, Blue/Purple trim, Yellow eyes
            AlienKind::Red => [MASTER_PALETTE[10], MASTER_PALETTE[9], MASTER_PALETTE[11]],
            // Yellow Flagship: Yellow hull, Red wingtips, Cyan/Blue cockpit
            AlienKind::Flagship => [MASTER_PALETTE[11], MASTER_PALETTE[10], MASTER_PALETTE[27]],
        }
    }

    fn render(&mut self) {
        self.framebuffer.fill(0);
        for i in (3..self.framebuffer.len()).step_by(4) {
            self.framebuffer[i] = 255;
        }

        // Background twinkling starfield
        for i in 0..self.stars.len() {
            let st = &self.stars[i];
            let twinkle = ((self.frame_count as u8).wrapping_add(st.phase) / 14) % 4 != 0;
            if twinkle {
                let x = st.x as i32;
                let y = st.y as i32;
                let col = st.color;
                self.put_px(x, y, col);
            }
        }

        self.render_top_hud();

        if self.state == GameState::Attract && self.attract_phase != 1 {
            self.render_attract();
            return;
        }

        self.render_aliens();
        self.render_shots_and_explosions();
        self.render_player();
        if self.state == GameState::Attract {
            let tag = if self.free_play {
                "FREE PLAY".to_string()
            } else {
                format!("CREDIT {:02}", self.credits)
            };
            self.draw_text(8, 242, &tag, MASTER_PALETTE[27]);
            self.draw_text(140, 242, "DEMO PLAY", MASTER_PALETTE[11]);
        } else {
            self.render_bottom_hud();
        }

        match self.state {
            GameState::Ready => {
                let msg = if self.active_player == 0 { "PLAYER 1" } else { "PLAYER 2" };
                self.draw_text_centered(148, msg, MASTER_PALETTE[27]);
                self.draw_text_centered(160, "READY!", MASTER_PALETTE[11]);
            }
            GameState::StageClear => {
                let msg = format!("STAGE {} CLEAR", self.active().round);
                self.draw_text_centered(148, &msg, MASTER_PALETTE[11]);
            }
            GameState::GameOver => {
                self.draw_text_centered(148, "GAME OVER", MASTER_PALETTE[23]);
            }
            GameState::HighScoreEntry => {
                self.render_high_score_entry();
            }
            _ => {}
        }
    }

    fn render_top_hud(&mut self) {
        let red = MASTER_PALETTE[23];
        let white = MASTER_PALETTE[3];
        self.draw_text(16, 0, "1UP", red);
        self.draw_text(72, 0, "HIGH SCORE", red);
        self.draw_text(184, 0, "2UP", red);

        let p1 = format!("{:>6}", self.players[0].score);
        let hi = format!("{:>6}", self.high_score);
        let p2 = if self.num_players == 2 {
            format!("{:>6}", self.players[1].score)
        } else {
            "      ".to_string()
        };
        self.draw_text(0, 8, &p1, white);
        self.draw_text(88, 8, &hi, white);
        self.draw_text(176, 8, &p2, white);
    }

    fn render_aliens(&mut self) {
        let aliens = self.players[self.active_player].aliens.clone();
        let flap = (self.frame_count / 14) % 2;
        for a in &aliens {
            if !a.alive {
                continue;
            }
            let base = if a.kind == AlienKind::Flagship {
                0x64
            } else {
                match a.state {
                    AlienState::Formation => {
                        if (flap as usize + a.form_col) % 2 == 0 { 0x40 } else { 0x44 }
                    }
                    AlienState::Peeling => 0x48,
                    AlienState::Diving => {
                        if a.vx.abs() > 0.7 { 0x54 } else { 0x5c }
                    }
                    AlienState::Returning => 0x4c,
                }
            };
            let flip = a.vx < 0.0 && a.state == AlienState::Diving;
            self.draw_sprite16_cols(
                a.x.round() as i32,
                a.y.round() as i32,
                base,
                Self::alien_colors(a.kind),
                flip,
                false,
            );
        }
    }

    fn render_shots_and_explosions(&mut self) {
        if self.missile_active {
            self.fill_rect(self.missile_x as i32, self.missile_y as i32, 2, 6, MASTER_PALETTE[11]);
        }
        let shots = self.enemy_shots.clone();
        for s in &shots {
            self.fill_rect(s.x as i32 - 1, s.y as i32 - 2, 2, 5, MASTER_PALETTE[3]);
        }
        let exps = self.explosions.clone();
        for e in &exps {
            let phase = (20 - e.timer.min(20)) / 5;
            let sp = match phase {
                0 => 0x70,
                1 => 0x74,
                2 => 0x78,
                _ => 0x7c,
            };
            let cols = if e.is_player {
                [MASTER_PALETTE[23], MASTER_PALETTE[11], MASTER_PALETTE[3]]
            } else {
                [MASTER_PALETTE[5], MASTER_PALETTE[10], MASTER_PALETTE[11]]
            };
            self.draw_sprite16_cols(e.x.round() as i32, e.y.round() as i32, sp, cols, false, false);
        }
        let pops = self.bonus_popups.clone();
        for pop in &pops {
            self.draw_sprite16_cols(
                pop.x,
                pop.y,
                pop.sprite_base,
                [MASTER_PALETTE[11], MASTER_PALETTE[10], MASTER_PALETTE[11]],
                false,
                false,
            );
        }
    }

    fn render_player(&mut self) {
        if self.state == GameState::PlayerDying {
            return;
        }
        let px = self.player_x.round() as i32;
        let py = PLAYER_Y as i32;
        self.draw_sprite16_cols(
            px,
            py,
            0x60,
            [MASTER_PALETTE[25], MASTER_PALETTE[26], MASTER_PALETTE[27]],
            false,
            false,
        );
        // Loaded ready missile at nose when not fired
        if !self.missile_active && self.state == GameState::Playing {
            self.fill_rect(px + 7, py - 3, 2, 4, MASTER_PALETTE[11]);
        }
    }

    fn render_bottom_hud(&mut self) {
        let p = self.active();
        let lives = (p.lives - 1).clamp(0, 5);
        let round = p.round;

        for i in 0..lives {
            // Compact mini Galaxip icon
            let lx = 6 + i * 14;
            let ly = 240;
            for sy in 0..12 {
                let fy = (sy * 16) / 12;
                for sx in 0..12 {
                    let fx = (sx * 16) / 12;
                    let qi = (fy / 8) * 2 + (fx / 8);
                    let q_idx = match qi {
                        0 => 0x62,
                        1 => 0x60,
                        2 => 0x63,
                        _ => 0x61,
                    };
                    let v = TILES_8X8[q_idx][(fy % 8) * 8 + (fx % 8)];
                    if v != 0 {
                        let col = MASTER_PALETTE[24 + v as usize];
                        self.put_px(lx + sx as i32, ly + sy as i32, col);
                    }
                }
            }
        }

        let tag = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CR {:02}", self.credits)
        };
        self.draw_text_centered(242, &tag, MASTER_PALETTE[27]);

        // Stage counter flags on bottom right
        let tens = (round / 10).min(2);
        let ones = (round % 10).min(5);
        let mut fx = WIDTH as i32 - 16;
        for _ in 0..ones {
            self.draw_sprite16_cols(
                fx,
                238,
                0x6c,
                [MASTER_PALETTE[10], MASTER_PALETTE[11], MASTER_PALETTE[23]],
                false,
                false,
            );
            fx -= 12;
        }
        for _ in 0..tens {
            self.draw_sprite16_cols(
                fx - 2,
                238,
                0x68,
                [MASTER_PALETTE[27], MASTER_PALETTE[11], MASTER_PALETTE[23]],
                false,
                false,
            );
            fx -= 15;
        }
    }

    fn render_attract(&mut self) {
        let cyan = MASTER_PALETTE[27];
        let red = MASTER_PALETTE[23];
        let yellow = MASTER_PALETTE[11];
        let white = MASTER_PALETTE[3];
        let purple = MASTER_PALETTE[14];
        let blue = MASTER_PALETTE[9];

        if self.attract_phase == 2 {
            self.draw_text_centered(32, "GALAXIAN", yellow);
            self.draw_text_centered(52, "TOP 5 PILOTS", cyan);
            let top5: Vec<(String, u32, u32)> = self
                .high_scores
                .iter()
                .take(5)
                .map(|e| (e.initials.iter().collect(), e.score, e.round))
                .collect();
            for (i, (init, sc, rnd)) in top5.iter().enumerate() {
                let line = format!("{}. {}  {:>5} R{}", i + 1, init, sc, rnd);
                self.draw_text(32, 72 + (i as i32) * 16, &line, if i == 0 { yellow } else { white });
            }

            self.draw_text_centered(166, "BONUS SHIP AT 7000 PTS", red);
            let blink = (self.frame_count / 24) % 2 == 0;
            let prompt = if self.free_play || self.credits > 0 {
                "PRESS 1P OR 2P START"
            } else {
                "INSERT COIN"
            };
            if blink {
                self.draw_text_centered(206, prompt, cyan);
            }
            let mode = if self.free_play {
                "FREE PLAY".to_string()
            } else {
                format!("CREDIT {:02}", self.credits)
            };
            self.draw_text(8, 240, &mode, cyan);
            return;
        }

        // Phase 0: Authentic MAME Galaxian sequential attract screen over starfield
        let t = self.attract_timer;
        let flap = (self.frame_count / 14) % 2;
        let anim_base = if flap == 0 { 0x40 } else { 0x44 };

        self.draw_text_centered(38, "WE ARE THE GALAXIANS", red);
        if t >= 40 {
            self.draw_text_centered(54, "MISSION: DESTROY ALIENS", red);
        }
        if t >= 80 {
            self.draw_text_centered(80, "- SCORE ADVANCE TABLE -", white);
        }
        if t >= 105 {
            self.draw_text(44, 96, "CONVOY  CHARGER", cyan);
        }
        if t >= 135 {
            self.draw_sprite16_cols(18, 110, 0x64, Self::alien_colors(AlienKind::Flagship), false, false);
            self.draw_text(44, 114, "60  150/200/300/800", yellow);
        }
        if t >= 165 {
            self.draw_sprite16_cols(18, 130, anim_base, Self::alien_colors(AlienKind::Red), false, false);
            self.draw_text(44, 134, "50     100", red);
        }
        if t >= 195 {
            self.draw_sprite16_cols(18, 150, anim_base, Self::alien_colors(AlienKind::Purple), false, false);
            self.draw_text(44, 154, "40      80", purple);
        }
        if t >= 225 {
            self.draw_sprite16_cols(18, 170, anim_base, Self::alien_colors(AlienKind::Blue), false, false);
            self.draw_text(44, 174, "30      60", blue);
        }

        let blink = (self.frame_count / 24) % 2 == 0;
        let prompt = if self.free_play || self.credits > 0 {
            "PRESS 1P OR 2P START"
        } else {
            "INSERT COIN"
        };
        if blink {
            self.draw_text_centered(212, prompt, yellow);
        }

        let mode = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CREDIT {:02}", self.credits)
        };
        self.draw_text(8, 240, &mode, cyan);
    }

    fn render_high_score_entry(&mut self) {
        self.fill_rect(20, 88, 184, 84, [0, 0, 0]);
        self.draw_text_centered(96, "NEW HIGH SCORE!", MASTER_PALETTE[11]);
        self.draw_text_centered(110, "ENTER INITIALS", MASTER_PALETTE[27]);
        for i in 0..3 {
            let x = 88 + (i as i32) * 20;
            let col = if i == self.hs_cursor {
                MASTER_PALETTE[23]
            } else {
                MASTER_PALETTE[3]
            };
            self.draw_char(x, 130, self.hs_initials[i], col);
            if i == self.hs_cursor && (self.frame_count / 10) % 2 == 0 {
                self.fill_rect(x, 140, 8, 2, MASTER_PALETTE[11]);
            }
        }
        self.draw_text_centered(154, "FIRE TO CONFIRM", MASTER_PALETTE[3]);
    }
}

impl Default for GalaxianGame {
    fn default() -> Self {
        Self::new(true)
    }
}
