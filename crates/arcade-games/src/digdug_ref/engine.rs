#![allow(dead_code, unused_imports, clippy::all)]
use crate::digdug_ref::assets::{FONT_TILES, MASTER_PALETTE, PF_TILES, SPRITES_16, SP_PALETTES};
use crate::digdug_ref::audio::{DigDugAudio, SAMPLES_PER_FRAME};

pub const WIDTH: usize = 224;
pub const HEIGHT: usize = 288;
pub const CELL: i32 = 16;
pub const GRID_COLS: i32 = 14;
pub const GRID_ROWS: i32 = 18;

pub const SURFACE_Y: i32 = 16; // Top of row 1 (player stands on grass at y=32, sprite top-left y=16)
pub const DIRT_TOP_Y: i32 = 32;
pub const DIRT_BOT_Y: i32 = 272;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn dx(self) -> i32 {
        match self {
            Dir::Left => -1,
            Dir::Right => 1,
            Dir::Up | Dir::Down => 0,
        }
    }

    fn dy(self) -> i32 {
        match self {
            Dir::Up => -1,
            Dir::Down => 1,
            Dir::Left | Dir::Right => 0,
        }
    }

    fn opp(self) -> Self {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub pump: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_pump: bool,
    pub coin1: bool,
    pub coin2: bool,
    pub start1: bool,
    pub start2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Pooka,
    Fygar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyState {
    Patrol,
    Ghost,
    FirePrep,
    Firing,
    Inflated,
    Popping,
    Crushed,
    Fleeing,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub id: usize,
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub dir: Dir,
    pub facing_right: bool,
    pub state: EnemyState,
    pub inflate: u8,         // 0..=4
    pub deflate_timer: u16,
    pub ghost_timer: u16,
    pub ghost_cd: u16,
    pub fire_timer: u16,
    pub fire_cd: u16,
    pub fire_reach: i32,
    pub pop_timer: u16,
    pub anim_tick: u16,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RockState {
    Resting,
    Wobbling,
    Falling,
    Cracking,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Rock {
    pub x: f32,
    pub y: f32,
    pub state: RockState,
    pub timer: u16,
    pub fall_dist: f32,
    pub kills: u8,
}

#[derive(Clone, Debug)]
pub struct Harpoon {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub dir: Dir,
    pub length: f32,
    pub extending: bool,
    pub tethered_id: Option<usize>,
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
pub struct BonusVeggie {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub timer: u16,
    pub sprite_idx: usize,
    pub pal_idx: usize,
    pub points: u32,
    pub name: &'static str,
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
    pub dirt: Vec<bool>,
    pub dug_cells: Vec<bool>,
    pub enemies: Vec<Enemy>,
    pub rocks: Vec<Rock>,
    pub rocks_fallen: u8,
    pub veggie_spawned: bool,
}

pub struct DigDugGame {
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
    pub player_y: f32,
    pub player_dir: Dir,
    pub player_facing_right: bool,
    pub player_moving: bool,
    pub player_digging: bool,
    pub player_anim: u16,
    pub pump_pose_timer: u16,
    pub harpoon: Harpoon,
    pub veggie: BonusVeggie,
    pub popups: Vec<ScorePopup>,

    pub state_timer: u16,
    pub attract_timer: u16,
    pub frame_count: u64,
    pub rng_state: u64,
    pub attract_demo_active: bool,
    pub prev_pump: bool,
    pub prev_coin1: bool,
    pub prev_coin2: bool,
    pub prev_start1: bool,
    pub prev_start2: bool,
    pub prev_hs_up: bool,
    pub prev_hs_down: bool,
    pub prev_hs_left: bool,
    pub prev_hs_right: bool,

    pub audio: DigDugAudio,
    pub last_audio_samples: Vec<f32>,
    pub framebuffer: [u8; WIDTH * HEIGHT * 4],
}

fn new_dirt_grid() -> (Vec<bool>, Vec<bool>) {
    let mut dirt = vec![false; WIDTH * HEIGHT];
    for y in DIRT_TOP_Y..DIRT_BOT_Y {
        for x in 0..WIDTH {
            dirt[y as usize * WIDTH + x as usize] = true;
        }
    }
    let dug_cells = vec![false; (GRID_COLS * GRID_ROWS) as usize];
    (dirt, dug_cells)
}

fn carve_circle_stamp(dirt: &mut [bool], cx: i32, cy: i32) {
    // 16x16 Dig Dug stamp centered around sprite top-left (cx, cy) -> center (cx+8, cy+8)
    for dy in 0..16 {
        let py = cy + dy;
        if py < DIRT_TOP_Y || py >= DIRT_BOT_Y {
            continue;
        }
        for dx in 0..16 {
            let px = cx + dx;
            if px < 0 || px >= WIDTH as i32 {
                continue;
            }
            let rx = (dx as f32 - 7.5).abs();
            let ry = (dy as f32 - 7.5).abs();
            if rx > 6.6 && ry > 5.6 || ry > 6.6 && rx > 5.6 {
                continue;
            }
            dirt[py as usize * WIDTH + px as usize] = false;
        }
    }
}

fn carve_tunnel_segment(dirt: &mut [bool], x0: i32, y0: i32, x1: i32, y1: i32) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for s in 0..=steps {
        let x = x0 + (x1 - x0) * s / steps;
        let y = y0 + (y1 - y0) * s / steps;
        carve_circle_stamp(dirt, x, y);
    }
}

fn make_enemy(id: usize, kind: EnemyKind, col: i32, row: i32, dir: Dir, round: u32) -> Enemy {
    let x = (col * CELL) as f32;
    let y = (row * CELL) as f32;
    let cd_base = 170_u16.saturating_sub((round as u16).saturating_mul(10)).max(65);
    Enemy {
        id,
        kind,
        x,
        y,
        spawn_x: x,
        spawn_y: y,
        dir,
        facing_right: dir == Dir::Right,
        state: EnemyState::Patrol,
        inflate: 0,
        deflate_timer: 0,
        ghost_timer: 0,
        ghost_cd: cd_base + ((id as u16) * 43) % 90,
        fire_timer: 0,
        fire_cd: 90 + ((id as u16) * 31) % 70,
        fire_reach: 44,
        pop_timer: 0,
        anim_tick: (id as u16) * 7,
        active: true,
    }
}

fn veggie_for_round(round: u32) -> (usize, usize, u32, &'static str) {
    // Sprites from dd1.14 bank (offset 192): #18..#28, #41 Galaxian
    match round {
        1 => (192 + 20, 5, 400, "CARROT"),
        2 => (192 + 19, 1, 600, "TURNIP"),
        3 => (192 + 25, 19, 800, "MUSHROOM"),
        4 | 5 => (192 + 27, 2, 1000, "CUCUMBER"),
        6 | 7 => (192 + 22, 14, 2000, "EGGPLANT"),
        8 | 9 => (192 + 24, 5, 3000, "TOMATO"),
        10 | 11 => (192 + 21, 1, 4000, "GARLIC"),
        12 | 13 => (192 + 26, 7, 5000, "PEPPER"),
        14 | 15 => (192 + 18, 20, 6000, "RUTABAGA"),
        16 | 17 => (192 + 23, 2, 7000, "MELON"),
        18 | 19 => (192 + 28, 11, 8000, "PINEAPPLE"),
        _ => (192 + 41, 7, 8000, "GALAXIAN"),
    }
}

fn setup_stage_layout(round: u32) -> (Vec<bool>, Vec<bool>, Vec<Enemy>, Vec<Rock>) {
    let (mut dirt, mut dug_cells) = new_dirt_grid();

    // Central vertical shaft down from grass surface into Dig Dug start room (col 6, row 8)
    carve_tunnel_segment(&mut dirt, 6 * CELL, 2 * CELL, 6 * CELL, 8 * CELL);
    carve_tunnel_segment(&mut dirt, 5 * CELL, 8 * CELL, 7 * CELL, 8 * CELL);

    let pattern = (round.saturating_sub(1)) % 4;
    let mut enemies = Vec::new();
    let mut rocks = Vec::new();

    match pattern {
        0 => {
            // Round 1 classic symmetrical chambers
            carve_tunnel_segment(&mut dirt, 2 * CELL, 4 * CELL, 2 * CELL, 8 * CELL);
            carve_tunnel_segment(&mut dirt, 9 * CELL, 3 * CELL, 12 * CELL, 3 * CELL);
            carve_tunnel_segment(&mut dirt, 10 * CELL, 6 * CELL, 10 * CELL, 11 * CELL);
            carve_tunnel_segment(&mut dirt, 2 * CELL, 13 * CELL, 5 * CELL, 13 * CELL);
            carve_tunnel_segment(&mut dirt, 8 * CELL, 14 * CELL, 11 * CELL, 14 * CELL);

            enemies.push(make_enemy(0, EnemyKind::Pooka, 2, 5, Dir::Down, round));
            enemies.push(make_enemy(1, EnemyKind::Pooka, 10, 3, Dir::Right, round));
            enemies.push(make_enemy(2, EnemyKind::Fygar, 10, 9, Dir::Up, round));
            enemies.push(make_enemy(3, EnemyKind::Pooka, 3, 13, Dir::Right, round));
            if round > 1 {
                enemies.push(make_enemy(4, EnemyKind::Fygar, 9, 14, Dir::Left, round));
            }
            rocks.push(Rock { x: 2.0 * CELL as f32, y: 2.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 11.0 * CELL as f32, y: 5.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 4.0 * CELL as f32, y: 11.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
        }
        1 => {
            // Round 2 cross chambers
            carve_tunnel_segment(&mut dirt, 1 * CELL, 4 * CELL, 4 * CELL, 4 * CELL);
            carve_tunnel_segment(&mut dirt, 9 * CELL, 4 * CELL, 12 * CELL, 4 * CELL);
            carve_tunnel_segment(&mut dirt, 2 * CELL, 9 * CELL, 2 * CELL, 14 * CELL);
            carve_tunnel_segment(&mut dirt, 11 * CELL, 9 * CELL, 11 * CELL, 14 * CELL);
            carve_tunnel_segment(&mut dirt, 5 * CELL, 13 * CELL, 8 * CELL, 13 * CELL);

            enemies.push(make_enemy(0, EnemyKind::Pooka, 2, 4, Dir::Right, round));
            enemies.push(make_enemy(1, EnemyKind::Fygar, 11, 4, Dir::Left, round));
            enemies.push(make_enemy(2, EnemyKind::Pooka, 2, 11, Dir::Down, round));
            enemies.push(make_enemy(3, EnemyKind::Fygar, 11, 11, Dir::Up, round));
            enemies.push(make_enemy(4, EnemyKind::Pooka, 6, 13, Dir::Right, round));
            if round >= 6 {
                enemies.push(make_enemy(5, EnemyKind::Fygar, 7, 13, Dir::Left, round));
            }
            rocks.push(Rock { x: 3.0 * CELL as f32, y: 2.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 9.0 * CELL as f32, y: 2.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 2.0 * CELL as f32, y: 7.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 10.0 * CELL as f32, y: 7.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
        }
        2 => {
            // Round 3 zigzag caves
            carve_tunnel_segment(&mut dirt, 1 * CELL, 3 * CELL, 1 * CELL, 7 * CELL);
            carve_tunnel_segment(&mut dirt, 10 * CELL, 3 * CELL, 12 * CELL, 3 * CELL);
            carve_tunnel_segment(&mut dirt, 4 * CELL, 11 * CELL, 4 * CELL, 15 * CELL);
            carve_tunnel_segment(&mut dirt, 9 * CELL, 8 * CELL, 9 * CELL, 12 * CELL);
            carve_tunnel_segment(&mut dirt, 7 * CELL, 15 * CELL, 11 * CELL, 15 * CELL);

            enemies.push(make_enemy(0, EnemyKind::Pooka, 1, 5, Dir::Up, round));
            enemies.push(make_enemy(1, EnemyKind::Fygar, 11, 3, Dir::Left, round));
            enemies.push(make_enemy(2, EnemyKind::Fygar, 9, 10, Dir::Down, round));
            enemies.push(make_enemy(3, EnemyKind::Pooka, 4, 13, Dir::Up, round));
            enemies.push(make_enemy(4, EnemyKind::Pooka, 9, 15, Dir::Left, round));
            if round >= 7 {
                enemies.push(make_enemy(5, EnemyKind::Fygar, 10, 15, Dir::Right, round));
            }
            rocks.push(Rock { x: 3.0 * CELL as f32, y: 4.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 10.0 * CELL as f32, y: 5.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 2.0 * CELL as f32, y: 10.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 11.0 * CELL as f32, y: 11.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
        }
        _ => {
            // Round 4+ deep maze
            carve_tunnel_segment(&mut dirt, 2 * CELL, 3 * CELL, 4 * CELL, 3 * CELL);
            carve_tunnel_segment(&mut dirt, 9 * CELL, 3 * CELL, 12 * CELL, 3 * CELL);
            carve_tunnel_segment(&mut dirt, 2 * CELL, 6 * CELL, 2 * CELL, 11 * CELL);
            carve_tunnel_segment(&mut dirt, 11 * CELL, 6 * CELL, 11 * CELL, 11 * CELL);
            carve_tunnel_segment(&mut dirt, 2 * CELL, 14 * CELL, 5 * CELL, 14 * CELL);
            carve_tunnel_segment(&mut dirt, 8 * CELL, 14 * CELL, 11 * CELL, 14 * CELL);

            enemies.push(make_enemy(0, EnemyKind::Pooka, 3, 3, Dir::Left, round));
            enemies.push(make_enemy(1, EnemyKind::Fygar, 10, 3, Dir::Right, round));
            enemies.push(make_enemy(2, EnemyKind::Pooka, 2, 8, Dir::Down, round));
            enemies.push(make_enemy(3, EnemyKind::Fygar, 11, 8, Dir::Up, round));
            enemies.push(make_enemy(4, EnemyKind::Fygar, 3, 14, Dir::Right, round));
            enemies.push(make_enemy(5, EnemyKind::Pooka, 10, 14, Dir::Left, round));
            rocks.push(Rock { x: 4.0 * CELL as f32, y: 5.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 9.0 * CELL as f32, y: 5.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 3.0 * CELL as f32, y: 11.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
            rocks.push(Rock { x: 10.0 * CELL as f32, y: 11.0 * CELL as f32, state: RockState::Resting, timer: 0, fall_dist: 0.0, kills: 0 });
        }
    }

    // Mark initially carved cells as dug so player doesn't get unearned dig points on existing chambers
    for row in 2..17 {
        for col in 0..GRID_COLS {
            let cx = col * CELL + 8;
            let cy = row * CELL + 8;
            if !dirt[cy as usize * WIDTH + cx as usize] {
                dug_cells[(row * GRID_COLS + col) as usize] = true;
            }
        }
    }

    // Ensure rocks sit firmly inside solid dirt initially
    for r in &rocks {
        let rx = r.x as i32;
        let ry = r.y as i32;
        for dy in 0..16 {
            for dx in 0..16 {
                let px = rx + dx;
                let py = ry + dy;
                if py >= DIRT_TOP_Y && py < DIRT_BOT_Y && px >= 0 && px < WIDTH as i32 {
                    dirt[py as usize * WIDTH + px as usize] = true;
                }
            }
        }
    }

    (dirt, dug_cells, enemies, rocks)
}

fn new_player_progress() -> PlayerProgress {
    let (dirt, dug_cells, enemies, rocks) = setup_stage_layout(1);
    PlayerProgress {
        score: 0,
        lives: 3,
        round: 1,
        next_extra_life: 20_000,
        dirt,
        dug_cells,
        enemies,
        rocks,
        rocks_fallen: 0,
        veggie_spawned: false,
    }
}

impl DigDugGame {
    pub fn new(free_play: bool) -> Self {
        let high_scores = vec![
            HighScoreEntry { initials: ['D', 'I', 'G'], score: 15_000, round: 5 },
            HighScoreEntry { initials: ['P', 'U', 'G'], score: 12_000, round: 4 },
            HighScoreEntry { initials: ['F', 'Y', 'G'], score: 10_000, round: 3 },
            HighScoreEntry { initials: ['R', 'O', 'K'], score: 8_000, round: 2 },
            HighScoreEntry { initials: ['B', 'U', 'G'], score: 6_000, round: 1 },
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
            player_x: 6.0 * CELL as f32,
            player_y: 8.0 * CELL as f32,
            player_dir: Dir::Right,
            player_facing_right: true,
            player_moving: false,
            player_digging: false,
            player_anim: 0,
            pump_pose_timer: 0,
            harpoon: Harpoon {
                active: false,
                x: 0.0,
                y: 0.0,
                dir: Dir::Right,
                length: 0.0,
                extending: false,
                tethered_id: None,
            },
            veggie: BonusVeggie {
                active: false,
                x: 6.0 * CELL as f32,
                y: 8.0 * CELL as f32,
                timer: 0,
                sprite_idx: 192 + 20,
                pal_idx: 5,
                points: 400,
                name: "CARROT",
            },
            popups: Vec::new(),
            state_timer: 0,
            attract_timer: 0,
            frame_count: 0,
            rng_state: 0x1982_D16D_0619,
            attract_demo_active: false,
            prev_pump: false,
            prev_coin1: false,
            prev_coin2: false,
            prev_start1: false,
            prev_start2: false,
            prev_hs_up: false,
            prev_hs_down: false,
            prev_hs_left: false,
            prev_hs_right: false,
            audio: DigDugAudio::new(),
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
            p.next_extra_life = if p.next_extra_life < 60_000 {
                60_000
            } else {
                p.next_extra_life.saturating_add(60_000)
            };
            self.audio.play_extra_life();
        }
        if p.score > self.high_score {
            self.high_score = p.score;
        }
    }

    fn start_game(&mut self, players_count: usize) {
        self.num_players = players_count.clamp(1, 2);
        self.active_player = 0;
        self.players = [new_player_progress(), new_player_progress()];
        self.attract_demo_active = false;
        self.load_active_player_round(false);
        self.state = GameState::Ready;
        self.state_timer = 110;
        self.audio.play_start_jingle();
    }

    fn load_active_player_round(&mut self, keep_dirt: bool) {
        let round = self.players[self.active_player].round;
        if !keep_dirt {
            let (dirt, dug_cells, enemies, rocks) = setup_stage_layout(round);
            let p = &mut self.players[self.active_player];
            p.dirt = dirt;
            p.dug_cells = dug_cells;
            p.enemies = enemies;
            p.rocks = rocks;
            p.rocks_fallen = 0;
            p.veggie_spawned = false;
        } else {
            for e in &mut self.players[self.active_player].enemies {
                if e.active {
                    e.x = e.spawn_x;
                    e.y = e.spawn_y;
                    e.state = EnemyState::Patrol;
                    e.inflate = 0;
                    e.ghost_timer = 0;
                    e.fire_timer = 0;
                }
            }
        }
        self.player_x = 6.0 * CELL as f32;
        self.player_y = 8.0 * CELL as f32;
        self.player_dir = Dir::Right;
        self.player_facing_right = true;
        self.player_moving = false;
        self.player_digging = false;
        self.pump_pose_timer = 0;
        self.harpoon.active = false;
        self.harpoon.tethered_id = None;
        self.veggie.active = false;
        self.popups.clear();
    }

    fn is_point_dug(&self, x: i32, y: i32) -> bool {
        if y < DIRT_TOP_Y {
            return true;
        }
        if x < 0 || x >= WIDTH as i32 || y >= DIRT_BOT_Y {
            return false;
        }
        !self.players[self.active_player].dirt[y as usize * WIDTH + x as usize]
    }

    fn dirt_fraction_at_rect(&self, x: i32, y: i32, w: i32, h: i32) -> f32 {
        let dirt = &self.players[self.active_player].dirt;
        let mut total = 0;
        let mut solid = 0;
        for py in y.max(DIRT_TOP_Y)..(y + h).min(DIRT_BOT_Y) {
            for px in x.max(0)..(x + w).min(WIDTH as i32) {
                total += 1;
                if dirt[py as usize * WIDTH + px as usize] {
                    solid += 1;
                }
            }
        }
        if total == 0 {
            0.0
        } else {
            solid as f32 / total as f32
        }
    }

    fn blocked_by_rock(&self, x: f32, y: f32) -> bool {
        for r in &self.players[self.active_player].rocks {
            if matches!(r.state, RockState::Resting | RockState::Wobbling | RockState::Falling)
                && (x - r.x).abs() < 13.0
                && (y - r.y).abs() < 13.0
            {
                return true;
            }
        }
        false
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count += 1;

        let coin_edge = (inputs.coin1 && !self.prev_coin1) || (inputs.coin2 && !self.prev_coin2);
        let start1_edge = inputs.start1 && !self.prev_start1;
        let start2_edge = inputs.start2 && !self.prev_start2;
        let pump_edge = inputs.pump && !self.prev_pump;
        self.prev_coin1 = inputs.coin1;
        self.prev_coin2 = inputs.coin2;
        self.prev_start1 = inputs.start1;
        self.prev_start2 = inputs.start2;

        if coin_edge && !self.free_play {
            self.credits = (self.credits + 1).min(99);
            self.audio.play_coin();
        }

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
                self.player_moving = false;
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Playing;
                }
            }
            GameState::Playing => {
                self.update_playing(inputs, pump_edge);
            }
            GameState::PlayerDying => {
                self.player_moving = false;
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.finish_player_death();
                }
            }
            GameState::StageClear => {
                self.player_moving = false;
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.players[self.active_player].round += 1;
                    self.load_active_player_round(false);
                    self.state = GameState::Ready;
                    self.state_timer = 95;
                    self.audio.play_start_jingle();
                }
            }
            GameState::HighScoreEntry => {
                self.player_moving = false;
                let (u, d, l, r, p) = if self.active_player == 1 {
                    (inputs.p2_up, inputs.p2_down, inputs.p2_left, inputs.p2_right, inputs.p2_pump)
                } else {
                    (inputs.up, inputs.down, inputs.left, inputs.right, inputs.pump)
                };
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
                let advance = (r && !self.prev_hs_right) || (p && !self.prev_pump);
                if advance {
                    if self.hs_cursor < 2 {
                        self.hs_cursor += 1;
                    } else {
                        self.record_high_score();
                        self.state = GameState::GameOver;
                        self.state_timer = 110;
                    }
                }
                self.prev_hs_up = u;
                self.prev_hs_down = d;
                self.prev_hs_left = l;
                self.prev_hs_right = r;
            }
            GameState::GameOver => {
                self.player_moving = false;
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Attract;
                    self.attract_demo_active = false;
                    self.attract_timer = 0;
                }
            }
        }

        self.prev_pump = inputs.pump || (self.active_player == 1 && inputs.p2_pump);
        self.prev_start1 = inputs.start1;
        self.prev_start2 = inputs.start2;

        let active_enemies = self.players[self.active_player]
            .enemies
            .iter()
            .filter(|e| e.active)
            .count();
        let hurry_up = self.state == GameState::Playing && active_enemies == 1;
        let moving_music = self.state == GameState::Playing && self.player_moving;
        self.last_audio_samples = self.audio.step_frame(moving_music, hurry_up);
        self.render();
    }

    fn step_attract(&mut self) {
        self.attract_timer = self.attract_timer.wrapping_add(1);
        if !self.attract_demo_active {
            self.player_moving = false;
            if self.attract_timer >= 420 {
                self.attract_demo_active = true;
                self.attract_timer = 0;
                self.active_player = 0;
                self.players[0] = new_player_progress();
                self.load_active_player_round(false);
            }
        } else {
            let demo_inputs = self.compute_demo_ai_inputs();
            let demo_pump_edge = demo_inputs.pump && !self.prev_pump;
            let saved_muted = self.audio.muted;
            let saved_hi = self.high_score;
            self.audio.muted = true;
            self.update_playing(demo_inputs, demo_pump_edge);
            self.audio.stop_all();
            self.audio.muted = saved_muted;
            self.high_score = saved_hi;
            self.prev_pump = demo_inputs.pump;

            if self.attract_timer >= 540 || self.state != GameState::Attract {
                self.state = GameState::Attract;
                self.attract_demo_active = false;
                self.attract_timer = 0;
                self.player_moving = false;
                self.players[0] = new_player_progress();
                self.load_active_player_round(false);
            }
        }
    }

    fn compute_demo_ai_inputs(&self) -> GameInputs {
        let mut inp = GameInputs::default();

        // If tethered to an enemy, keep pumping rapidly to pop it!
        if self.harpoon.tethered_id.is_some() {
            inp.pump = (self.frame_count % 6) < 3;
            return inp;
        }

        // Check if any nearby active enemy is in pump range -> face & pump!
        for e in &self.players[0].enemies {
            if !e.active || matches!(e.state, EnemyState::Ghost | EnemyState::Popping | EnemyState::Crushed) {
                continue;
            }
            let dx = e.x - self.player_x;
            let dy = e.y - self.player_y;
            if dx.abs() < 34.0 && dy.abs() < 12.0 {
                let want_right = dx >= 0.0;
                if (want_right && self.player_dir == Dir::Right)
                    || (!want_right && self.player_dir == Dir::Left)
                {
                    inp.pump = (self.frame_count % 8) < 4;
                } else if want_right {
                    inp.right = true;
                } else {
                    inp.left = true;
                }
                return inp;
            }
            if dy.abs() < 34.0 && dx.abs() < 12.0 {
                let want_down = dy >= 0.0;
                if (want_down && self.player_dir == Dir::Down)
                    || (!want_down && self.player_dir == Dir::Up)
                {
                    inp.pump = (self.frame_count % 8) < 4;
                } else if want_down {
                    inp.down = true;
                } else {
                    inp.up = true;
                }
                return inp;
            }
        }

        // Phase A: Tunnel left to col 2, then up under the rock at (2, 2) to trigger a rock drop,
        // and engage the Pooka along the way!
        let rock0_resting = self
            .players[0]
            .rocks
            .first()
            .map(|r| r.state == RockState::Resting)
            .unwrap_or(false);
        let rock0_wobbling = self
            .players[0]
            .rocks
            .first()
            .map(|r| matches!(r.state, RockState::Wobbling | RockState::Falling))
            .unwrap_or(false);

        let (tx, ty) = if rock0_wobbling {
            // Step safely to the right of the falling rock!
            (4.0 * CELL as f32, 4.0 * CELL as f32)
        } else if rock0_resting && self.attract_timer < 320 {
            if (self.player_x - 2.0 * CELL as f32).abs() > 8.0 {
                (2.0 * CELL as f32, self.player_y)
            } else {
                (2.0 * CELL as f32, 3.0 * CELL as f32)
            }
        } else if let Some(e) = self.players[0].enemies.iter().find(|e| e.active) {
            (e.x, e.y)
        } else {
            (6.0 * CELL as f32, 8.0 * CELL as f32)
        };

        let dx = tx - self.player_x;
        let dy = ty - self.player_y;
        if dx.abs() > dy.abs() {
            if dx < -2.0 {
                inp.left = true;
            } else if dx > 2.0 {
                inp.right = true;
            }
        } else if dy < -2.0 {
            inp.up = true;
        } else if dy > 2.0 {
            inp.down = true;
        }
        inp
    }

    fn update_playing(&mut self, inputs: GameInputs, raw_pump_edge: bool) {
        let (up, down, left, right, pump) = if self.active_player == 1 {
            (inputs.p2_up, inputs.p2_down, inputs.p2_left, inputs.p2_right, inputs.p2_pump)
        } else {
            (inputs.up, inputs.down, inputs.left, inputs.right, inputs.pump)
        };
        let pump_edge = if self.active_player == 1 {
            pump && !self.prev_pump
        } else {
            raw_pump_edge
        };

        // 1. Popups tick
        for pop in &mut self.popups {
            pop.timer = pop.timer.saturating_sub(1);
        }
        self.popups.retain(|p| p.timer > 0);

        // 2. Harpoon / Pumping
        self.update_harpoon(pump, pump_edge);

        // 3. Player movement (locked while shooting/pumping)
        self.update_player(up, down, left, right);

        // 4. Rocks
        self.update_rocks();

        // 5. Bonus Veggie
        self.update_veggie();

        // 6. Enemies (AI, ghosting, fire, inflate/pop)
        self.update_enemies();

        // 7. Check round completion
        let any_alive_or_popping = self.players[self.active_player]
            .enemies
            .iter()
            .any(|e| e.active);
        if !any_alive_or_popping && self.state == GameState::Playing {
            self.state = GameState::StageClear;
            self.state_timer = 110;
            self.audio.play_stage_clear();
        }
    }

    fn update_harpoon(&mut self, pump_held: bool, pump_edge: bool) {
        if self.pump_pose_timer > 0 {
            self.pump_pose_timer -= 1;
        }

        if let Some(eid) = self.harpoon.tethered_id {
            let mut still_valid = false;
            let mut pop_score_info: Option<(i32, i32, u32)> = None;
            let dir = self.harpoon.dir;
            if let Some(e) = self.players[self.active_player].enemies.iter_mut().find(|e| e.id == eid) {
                if e.active && e.state == EnemyState::Inflated {
                    still_valid = true;
                    if pump_edge || (pump_held && self.pump_pose_timer == 0) {
                        e.inflate = e.inflate.saturating_add(1);
                        e.deflate_timer = 72;
                        self.pump_pose_timer = 14;
                        if e.inflate >= 4 {
                            e.state = EnemyState::Popping;
                            e.pop_timer = 14;
                            let layer = depth_layer(e.y as i32 + 8);
                            let base = match layer {
                                0 => 200,
                                1 => 300,
                                2 => 400,
                                _ => 500,
                            };
                            let horiz = matches!(dir, Dir::Left | Dir::Right);
                            let pts = if e.kind == EnemyKind::Fygar && horiz {
                                base * 2
                            } else {
                                base
                            };
                            pop_score_info = Some((e.x as i32, e.y as i32, pts));
                            still_valid = false;
                        } else {
                            self.audio.play_pump_inflate(e.inflate);
                        }
                    }
                }
            }
            if let Some((sx, sy, pts)) = pop_score_info {
                self.add_score(pts);
                self.popups.push(ScorePopup {
                    x: sx,
                    y: sy,
                    text: pts.to_string(),
                    timer: 50,
                    color: MASTER_PALETTE[21],
                });
                self.audio.play_enemy_pop();
            }
            if !still_valid {
                self.harpoon.active = false;
                self.harpoon.tethered_id = None;
            }
            return;
        }

        if !self.harpoon.active {
            if pump_edge {
                self.harpoon.active = true;
                self.harpoon.extending = true;
                self.harpoon.dir = self.player_dir;
                self.harpoon.length = 4.0;
                self.harpoon.x = self.player_x + 8.0 + (self.player_dir.dx() as f32) * 8.0;
                self.harpoon.y = self.player_y + 8.0 + (self.player_dir.dy() as f32) * 8.0;
                self.pump_pose_timer = 10;
                self.audio.play_pump_throw();
            }
            return;
        }

        if self.harpoon.extending {
            let speed = 4.5;
            self.harpoon.length += speed;
            self.harpoon.x = self.player_x + 8.0 + (self.harpoon.dir.dx() as f32) * (6.0 + self.harpoon.length);
            self.harpoon.y = self.player_y + 8.0 + (self.harpoon.dir.dy() as f32) * (6.0 + self.harpoon.length);

            let tip_x = self.harpoon.x as i32;
            let tip_y = self.harpoon.y as i32;

            // Check enemy hit
            let mut hit_id: Option<usize> = None;
            for e in &mut self.players[self.active_player].enemies {
                if !e.active || matches!(e.state, EnemyState::Ghost | EnemyState::Popping | EnemyState::Crushed) {
                    continue;
                }
                if (self.harpoon.x - (e.x + 8.0)).abs() < 11.0 && (self.harpoon.y - (e.y + 8.0)).abs() < 11.0 {
                    e.state = EnemyState::Inflated;
                    e.inflate = 1;
                    e.deflate_timer = 72;
                    e.fire_timer = 0;
                    hit_id = Some(e.id);
                    break;
                }
            }
            if let Some(eid) = hit_id {
                self.harpoon.extending = false;
                self.harpoon.tethered_id = Some(eid);
                self.pump_pose_timer = 14;
                self.audio.play_pump_inflate(1);
                return;
            }

            // Stop at solid uncarved dirt or screen edge
            let hit_wall = tip_x < 2
                || tip_x >= WIDTH as i32 - 2
                || tip_y < SURFACE_Y
                || tip_y >= DIRT_BOT_Y - 2
                || !self.is_point_dug(tip_x, tip_y);

            if hit_wall || self.harpoon.length >= 34.0 {
                self.harpoon.extending = false;
            }
        } else {
            self.harpoon.length -= 5.0;
            self.harpoon.x = self.player_x + 8.0 + (self.harpoon.dir.dx() as f32) * (6.0 + self.harpoon.length);
            self.harpoon.y = self.player_y + 8.0 + (self.harpoon.dir.dy() as f32) * (6.0 + self.harpoon.length);
            if self.harpoon.length <= 0.0 {
                self.harpoon.active = false;
            }
        }
    }

    fn update_player(&mut self, up: bool, down: bool, left: bool, right: bool) {
        if self.harpoon.active {
            self.player_moving = false;
            // Cancel tether if player taps directional input away from enemy
            if up || down || left || right {
                if self.harpoon.tethered_id.is_some() && !self.prev_pump {
                    self.harpoon.tethered_id = None;
                    self.harpoon.active = false;
                }
            }
            return;
        }

        let desired = if up && !down {
            Some(Dir::Up)
        } else if down && !up {
            Some(Dir::Down)
        } else if left && !right {
            Some(Dir::Left)
        } else if right && !left {
            Some(Dir::Right)
        } else {
            None
        };

        let Some(dir) = desired else {
            self.player_moving = false;
            self.player_digging = false;
            return;
        };

        // Arcade 4-way grid alignment / corner assist onto 16px track
        let mut nx = self.player_x;
        let mut ny = self.player_y;
        let snap_speed = 1.4_f32;

        if matches!(dir, Dir::Left | Dir::Right) {
            let target_y = ((ny / CELL as f32).round() * CELL as f32).clamp(SURFACE_Y as f32, (16 * CELL) as f32);
            let dy = target_y - ny;
            if dy.abs() > 0.25 {
                ny += dy.signum() * dy.abs().min(snap_speed);
            } else {
                ny = target_y;
            }
        } else {
            let target_x = ((nx / CELL as f32).round() * CELL as f32).clamp(0.0, (13 * CELL) as f32);
            let dx = target_x - nx;
            if dx.abs() > 0.25 {
                nx += dx.signum() * dx.abs().min(snap_speed);
            } else {
                nx = target_x;
            }
        }

        // Check if currently digging dirt ahead
        let probe_x = (nx as i32 + 8 + dir.dx() * 8).clamp(0, WIDTH as i32 - 1);
        let probe_y = (ny as i32 + 8 + dir.dy() * 8).clamp(0, HEIGHT as i32 - 1);
        let digging_now = ny >= DIRT_TOP_Y as f32 - 4.0 && !self.is_point_dug(probe_x, probe_y);
        let speed = if digging_now { 0.88 } else { 1.32 };

        let cand_x = (nx + dir.dx() as f32 * speed).clamp(0.0, (13 * CELL) as f32);
        let cand_y = (ny + dir.dy() as f32 * speed).clamp(SURFACE_Y as f32, (16 * CELL) as f32);

        if !self.blocked_by_rock(cand_x, cand_y) {
            self.player_x = cand_x;
            self.player_y = cand_y;
            self.player_dir = dir;
            if dir == Dir::Left {
                self.player_facing_right = false;
            } else if dir == Dir::Right {
                self.player_facing_right = true;
            }
            self.player_moving = true;
            self.player_digging = digging_now;
            self.player_anim = self.player_anim.wrapping_add(1);

            // Carve dirt around Dig Dug & award 10 pts when entering an undug 16x16 cell
            let cx = self.player_x.round() as i32;
            let cy = self.player_y.round() as i32;
            carve_circle_stamp(&mut self.players[self.active_player].dirt, cx, cy);
            let col = ((cx + 8) / CELL).clamp(0, GRID_COLS - 1);
            let row = ((cy + 8) / CELL).clamp(0, GRID_ROWS - 1);
            if row >= 2 && row <= 16 {
                let cidx = (row * GRID_COLS + col) as usize;
                if !self.players[self.active_player].dug_cells[cidx] {
                    self.players[self.active_player].dug_cells[cidx] = true;
                    self.add_score(10);
                }
            }
        } else {
            self.player_dir = dir;
            self.player_moving = false;
            self.player_digging = false;
        }
    }

    fn update_rocks(&mut self) {
        let px = self.player_x;
        let py = self.player_y;
        let mut total_crush_score: Vec<(i32, i32, u32)> = Vec::new();
        let mut player_crushed = false;
        let mut played_fall = false;
        let mut played_crush = false;

        let rock_count = self.players[self.active_player].rocks.len();
        for ri in 0..rock_count {
            let r = self.players[self.active_player].rocks[ri].clone();
            match r.state {
                RockState::Resting => {
                    // If solid dirt fraction under bottom of rock drops below 0.35 -> wobble!
                    let frac = self.dirt_fraction_at_rect(r.x as i32 + 2, r.y as i32 + 16, 12, 8);
                    let player_under = (px - r.x).abs() < 12.0 && py > r.y && py < r.y + 22.0;
                    if frac < 0.35 || player_under {
                        let rk = &mut self.players[self.active_player].rocks[ri];
                        rk.state = RockState::Wobbling;
                        rk.timer = 40;
                    }
                }
                RockState::Wobbling => {
                    let rk = &mut self.players[self.active_player].rocks[ri];
                    if rk.timer > 0 {
                        rk.timer -= 1;
                    } else {
                        rk.state = RockState::Falling;
                        rk.fall_dist = 0.0;
                        self.players[self.active_player].rocks_fallen =
                            self.players[self.active_player].rocks_fallen.saturating_add(1);
                        played_fall = true;
                    }
                }
                RockState::Falling => {
                    let speed = 2.6_f32;
                    let new_y = r.y + speed;
                    let new_fall = r.fall_dist + speed;
                    // Check hitting player
                    if (px - r.x).abs() < 12.0 && (py - new_y).abs() < 12.0 {
                        player_crushed = true;
                    }
                    // Check crushing enemies
                    let mut kills = r.kills;
                    for e in &mut self.players[self.active_player].enemies {
                        if !e.active || e.state == EnemyState::Popping {
                            continue;
                        }
                        if e.state == EnemyState::Crushed {
                            if (e.x - r.x).abs() < 14.0 && (e.y - new_y).abs() < 18.0 {
                                e.y = new_y + 4.0;
                            }
                            continue;
                        }
                        if (e.x - r.x).abs() < 13.0 && (e.y - new_y).abs() < 13.0 {
                            e.state = EnemyState::Crushed;
                            e.inflate = 0;
                            e.fire_timer = 0;
                            kills = kills.saturating_add(1);
                        }
                    }

                    // Carve tunnel path behind falling rock
                    carve_circle_stamp(&mut self.players[self.active_player].dirt, r.x as i32, new_y as i32);

                    let bottom_y = new_y as i32 + 16;
                    let support = self.dirt_fraction_at_rect(r.x as i32 + 2, bottom_y, 12, 4);
                    let hit_bottom = new_y >= (16 * CELL) as f32 || (new_fall >= 16.0 && support >= 0.60);

                    let rk = &mut self.players[self.active_player].rocks[ri];
                    rk.y = new_y;
                    rk.fall_dist = new_fall;
                    rk.kills = kills;

                    if hit_bottom {
                        rk.state = RockState::Cracking;
                        rk.timer = 26;
                        played_crush = true;
                        for e in &mut self.players[self.active_player].enemies {
                            if e.active && e.state == EnemyState::Crushed {
                                e.active = false;
                            }
                        }
                        if kills > 0 {
                            let bonus = match kills {
                                1 => 1_000,
                                2 => 2_500,
                                3 => 4_000,
                                4 => 6_000,
                                5 => 8_000,
                                6 => 10_000,
                                7 => 12_000,
                                _ => 15_000,
                            };
                            total_crush_score.push((r.x as i32, new_y as i32, bonus));
                        }
                    }
                }
                RockState::Cracking => {
                    let rk = &mut self.players[self.active_player].rocks[ri];
                    if rk.timer > 0 {
                        rk.timer -= 1;
                    } else {
                        rk.state = RockState::Gone;
                    }
                }
                RockState::Gone => {}
            }
        }

        if played_fall {
            self.audio.play_rock_fall();
        }
        if played_crush {
            self.audio.play_rock_crush();
        }
        for (sx, sy, pts) in total_crush_score {
            self.add_score(pts);
            self.popups.push(ScorePopup {
                x: sx,
                y: sy,
                text: pts.to_string(),
                timer: 65,
                color: MASTER_PALETTE[22],
            });
        }
        if player_crushed {
            self.kill_player();
        }

        // Spawn bonus veggie once 2 rocks have fallen
        let p = &mut self.players[self.active_player];
        if !p.veggie_spawned && p.rocks_fallen >= 2 {
            p.veggie_spawned = true;
            let (sprite_idx, pal_idx, points, name) = veggie_for_round(p.round);
            self.veggie = BonusVeggie {
                active: true,
                x: 6.0 * CELL as f32,
                y: 8.0 * CELL as f32,
                timer: 480,
                sprite_idx,
                pal_idx,
                points,
                name,
            };
        }
    }

    fn update_veggie(&mut self) {
        if !self.veggie.active {
            return;
        }
        if self.veggie.timer == 0 {
            self.veggie.active = false;
            return;
        }
        self.veggie.timer -= 1;
        if (self.player_x - self.veggie.x).abs() < 12.0 && (self.player_y - self.veggie.y).abs() < 12.0 {
            let pts = self.veggie.points;
            let sx = self.veggie.x as i32;
            let sy = self.veggie.y as i32;
            self.veggie.active = false;
            self.add_score(pts);
            self.audio.play_veggie();
            self.popups.push(ScorePopup {
                x: sx,
                y: sy,
                text: pts.to_string(),
                timer: 60,
                color: MASTER_PALETTE[20],
            });
        }
    }

    fn enemy_can_step(&self, x: f32, y: f32, dir: Dir) -> bool {
        let nx = x + dir.dx() as f32 * 4.0;
        let ny = y + dir.dy() as f32 * 4.0;
        if nx < 0.0 || nx > (13 * CELL) as f32 || ny < SURFACE_Y as f32 || ny > (16 * CELL) as f32 {
            return false;
        }
        if self.blocked_by_rock(nx, ny) {
            return false;
        }
        if ny < DIRT_TOP_Y as f32 {
            return matches!(dir, Dir::Left | Dir::Right | Dir::Down);
        }
        let cx = nx as i32 + 8 + dir.dx() * 6;
        let cy = ny as i32 + 8 + dir.dy() * 6;
        self.is_point_dug(cx, cy)
    }

    fn update_enemies(&mut self) {
        let round = self.players[self.active_player].round;
        let speed_base = (0.72 + (round.min(10) as f32) * 0.045).min(1.22);
        let px = self.player_x;
        let py = self.player_y;
        let alive_count = self.players[self.active_player]
            .enemies
            .iter()
            .filter(|e| e.active && e.state != EnemyState::Popping)
            .count();

        let mut kill_player_hit = false;
        let mut play_fire_sfx = false;
        let mut play_flee_sfx = false;

        let len = self.players[self.active_player].enemies.len();
        for idx in 0..len {
            let mut e = self.players[self.active_player].enemies[idx].clone();
            if !e.active {
                continue;
            }
            e.anim_tick = e.anim_tick.wrapping_add(1);

            if alive_count == 1
                && matches!(e.state, EnemyState::Patrol | EnemyState::Ghost | EnemyState::FirePrep)
            {
                e.state = EnemyState::Fleeing;
            }

            match e.state {
                EnemyState::Popping => {
                    if e.pop_timer > 0 {
                        e.pop_timer -= 1;
                    } else {
                        e.active = false;
                    }
                }
                EnemyState::Crushed => {
                    // Moves with falling rock in update_rocks
                }
                EnemyState::Inflated => {
                    if e.deflate_timer > 0 {
                        e.deflate_timer -= 1;
                    } else if e.inflate > 0 {
                        e.inflate -= 1;
                        e.deflate_timer = 55;
                        if e.inflate == 0 {
                            e.state = EnemyState::Patrol;
                        }
                    }
                }
                EnemyState::FirePrep => {
                    if e.fire_timer > 0 {
                        e.fire_timer -= 1;
                    } else {
                        e.state = EnemyState::Firing;
                        e.fire_timer = 26;
                        // Compute unobstructed fire reach ahead in dirt
                        let fdir: i32 = if e.facing_right { 1 } else { -1 };
                        let mut reach = 16;
                        while reach < 48 {
                            let tx = e.x as i32 + 8 + fdir * (8 + reach);
                            let ty = e.y as i32 + 8;
                            if tx < 0 || tx >= WIDTH as i32 || !self.is_point_dug(tx, ty) {
                                break;
                            }
                            reach += 4;
                        }
                        e.fire_reach = reach;
                        play_fire_sfx = true;
                    }
                }
                EnemyState::Firing => {
                    // Check flame collision with player
                    let fdir: f32 = if e.facing_right { 1.0 } else { -1.0 };
                    let fx0 = e.x + 8.0 + fdir * 8.0;
                    let fx1 = fx0 + fdir * e.fire_reach as f32;
                    let min_x = fx0.min(fx1);
                    let max_x = fx0.max(fx1);
                    if (py + 8.0 - (e.y + 8.0)).abs() < 11.0 && px + 12.0 >= min_x && px + 4.0 <= max_x {
                        kill_player_hit = true;
                    }
                    if e.fire_timer > 0 {
                        e.fire_timer -= 1;
                    } else {
                        e.state = EnemyState::Patrol;
                        e.fire_cd = 110;
                    }
                }
                EnemyState::Ghost => {
                    let ghost_speed = speed_base * 0.72;
                    let dx = px - e.x;
                    let dy = py - e.y;
                    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                    e.x = (e.x + (dx / dist) * ghost_speed).clamp(0.0, (13 * CELL) as f32);
                    e.y = (e.y + (dy / dist) * ghost_speed).clamp(SURFACE_Y as f32, (16 * CELL) as f32);
                    e.facing_right = dx >= 0.0;
                    e.ghost_timer = e.ghost_timer.saturating_add(1);

                    // Materialize when inside open dug tunnel & past min ghost time
                    let aligned_x = (e.x - (e.x / CELL as f32).round() * CELL as f32).abs() < 3.5;
                    let aligned_y = (e.y - (e.y / CELL as f32).round() * CELL as f32).abs() < 3.5;
                    if e.ghost_timer > 42
                        && (aligned_x || aligned_y)
                        && self.is_point_dug(e.x as i32 + 8, e.y as i32 + 8)
                        && (dist < 44.0 || e.ghost_timer > 155)
                    {
                        e.x = (e.x / CELL as f32).round() * CELL as f32;
                        e.y = (e.y / CELL as f32).round() * CELL as f32;
                        e.state = EnemyState::Patrol;
                        e.ghost_timer = 0;
                        e.ghost_cd = 135;
                    }
                }
                EnemyState::Fleeing => {
                    play_flee_sfx = (e.anim_tick % 16) == 0;
                    // Phase smoothly toward surface top-left exit (-16, 16)
                    let target_x = if e.y > (SURFACE_Y + 4) as f32 { 4.0 * CELL as f32 } else { -18.0 };
                    let target_y = SURFACE_Y as f32;
                    let dx = target_x - e.x;
                    let dy = target_y - e.y;
                    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                    let flee_speed = speed_base * 1.15;
                    e.x += (dx / dist) * flee_speed;
                    e.y += (dy / dist) * flee_speed;
                    e.facing_right = dx >= 0.0;
                    if e.x <= -14.0 {
                        e.active = false;
                    }
                }
                EnemyState::Patrol => {
                    // Trigger Fygar fire breath if aligned horizontally with Dig Dug
                    if e.kind == EnemyKind::Fygar {
                        if e.fire_cd > 0 {
                            e.fire_cd -= 1;
                        } else if (e.y - py).abs() < 10.0 && (e.x - px).abs() < 64.0 && e.y >= DIRT_TOP_Y as f32 {
                            e.facing_right = px >= e.x;
                            e.dir = if e.facing_right { Dir::Right } else { Dir::Left };
                            e.state = EnemyState::FirePrep;
                            e.fire_timer = 28;
                            self.players[self.active_player].enemies[idx] = e;
                            continue;
                        }
                    }

                    // Trigger ghost mode periodically
                    if e.ghost_cd > 0 {
                        e.ghost_cd -= 1;
                    } else {
                        e.state = EnemyState::Ghost;
                        e.ghost_timer = 0;
                        self.players[self.active_player].enemies[idx] = e;
                        continue;
                    }

                    // Grid-intersection direction selection
                    let gx = (e.x / CELL as f32).round() * CELL as f32;
                    let gy = (e.y / CELL as f32).round() * CELL as f32;
                    if (e.x - gx).abs() < 1.2 && (e.y - gy).abs() < 1.2 {
                        e.x = gx;
                        e.y = gy;
                        let dirs = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];
                        let mut valid: Vec<Dir> = dirs
                            .into_iter()
                            .filter(|&d| self.enemy_can_step(e.x, e.y, d))
                            .collect();
                        if valid.len() > 1 {
                            valid.retain(|&d| d != e.dir.opp());
                        }
                        if !valid.is_empty() {
                            if !valid.contains(&e.dir) || ((self.next_rand() % 5) == 0 && valid.len() > 1) {
                                // Bias gently toward player
                                valid.sort_by_key(|&d| {
                                    let tx = e.x + d.dx() as f32 * 16.0;
                                    let ty = e.y + d.dy() as f32 * 16.0;
                                    ((tx - px).powi(2) + (ty - py).powi(2)) as i32
                                });
                                let pick = if (self.next_rand() % 4) != 0 {
                                    valid[0]
                                } else {
                                    valid[(self.next_rand() as usize) % valid.len()]
                                };
                                e.dir = pick;
                            }
                        } else {
                            e.dir = e.dir.opp();
                        }
                    }

                    if self.enemy_can_step(e.x, e.y, e.dir) {
                        e.x += e.dir.dx() as f32 * speed_base;
                        e.y += e.dir.dy() as f32 * speed_base;
                        if e.dir == Dir::Left {
                            e.facing_right = false;
                        } else if e.dir == Dir::Right {
                            e.facing_right = true;
                        }
                    } else {
                        e.dir = e.dir.opp();
                    }
                }
            }

            // Deadly contact with Dig Dug (only active normal Patrol / Ghost / Fleeing enemies)
            if e.active
                && matches!(e.state, EnemyState::Patrol | EnemyState::Ghost | EnemyState::Fleeing | EnemyState::FirePrep)
                && (e.x - px).abs() < 11.0
                && (e.y - py).abs() < 11.0
            {
                kill_player_hit = true;
            }

            self.players[self.active_player].enemies[idx] = e;
        }

        if play_fire_sfx {
            self.audio.play_fire();
        }
        if play_flee_sfx {
            self.audio.play_flee_beep();
        }
        if kill_player_hit && self.state == GameState::Playing {
            self.kill_player();
        }
    }

    fn kill_player(&mut self) {
        if self.state != GameState::Playing {
            return;
        }
        self.state = GameState::PlayerDying;
        self.state_timer = 85;
        self.harpoon.active = false;
        self.harpoon.tethered_id = None;
        self.player_moving = false;
        self.audio.play_death();
    }

    fn finish_player_death(&mut self) {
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
                self.state_timer = 110;
            }
        } else {
            self.load_active_player_round(true);
            self.state = GameState::Ready;
            self.state_timer = 85;
            self.audio.play_start_jingle();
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

    fn draw_char(&mut self, x: i32, y: i32, ch: char, rgb: [u8; 3]) {
        let tile_idx = match ch {
            '0'..='9' => 0x10 + (ch as usize - '0' as usize),
            'A'..='Z' => 0x1A + (ch as usize - 'A' as usize),
            'a'..='z' => 0x1A + (ch as usize - 'a' as usize),
            '-' => {
                for px in x + 1..x + 7 {
                    self.put_px(px, y + 4, rgb);
                    self.put_px(px, y + 3, rgb);
                }
                return;
            }
            ':' => {
                self.fill_rect(x + 3, y + 2, 2, 2, rgb);
                self.fill_rect(x + 3, y + 5, 2, 2, rgb);
                return;
            }
            '!' => 0x34,
            '.' => {
                self.fill_rect(x + 3, y + 5, 2, 2, rgb);
                return;
            }
            _ => return,
        };
        let glyph = &FONT_TILES[tile_idx];
        for r in 0..8 {
            for c in 0..8 {
                if glyph[r * 8 + c] != 0 {
                    self.put_px(x + c as i32, y + r as i32, rgb);
                }
            }
        }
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

    fn draw_sprite_ex(
        &mut self,
        dx: i32,
        dy: i32,
        sprite_idx: usize,
        pal_idx: usize,
        h_flip: bool,
        rot_mode: u8, // 0=normal, 1=90CW (Down), 2=90CCW (Up)
    ) {
        let sp = &SPRITES_16[sprite_idx & 0xff];
        let pal = &SP_PALETTES[pal_idx & 63];
        for sy in 0..16 {
            for sx in 0..16 {
                let c = sp[sy * 16 + sx];
                if c == 0 {
                    continue;
                }
                let raw_col = pal[c as usize];
                if raw_col == 15 {
                    continue;
                }
                let rgb = MASTER_PALETTE[16 + (raw_col as usize & 0xf)];
                let fx = if h_flip { 15 - sx } else { sx };
                let (rx, ry) = match rot_mode {
                    1 => (15 - sy as i32, fx as i32), // 90 CW
                    2 => (sy as i32, 15 - fx as i32), // 90 CCW
                    _ => (fx as i32, sy as i32),
                };
                self.put_px(dx + rx, dy + ry, rgb);
            }
        }
    }

    fn draw_sprite_scaled(
        &mut self,
        cx: i32,
        cy: i32,
        sprite_idx: usize,
        pal_idx: usize,
        h_flip: bool,
        scale_num: i32,
        scale_den: i32,
    ) {
        let size = (16 * scale_num) / scale_den;
        let x0 = cx - size / 2;
        let y0 = cy - size / 2;
        let sp = &SPRITES_16[sprite_idx & 0xff];
        let pal = &SP_PALETTES[pal_idx & 63];
        for oy in 0..size {
            let sy = ((oy * 16) / size).clamp(0, 15) as usize;
            for ox in 0..size {
                let raw_sx = ((ox * 16) / size).clamp(0, 15) as usize;
                let sx = if h_flip { 15 - raw_sx } else { raw_sx };
                let c = sp[sy * 16 + sx];
                if c == 0 {
                    continue;
                }
                let raw_col = pal[c as usize];
                if raw_col == 15 {
                    continue;
                }
                let rgb = MASTER_PALETTE[16 + (raw_col as usize & 0xf)];
                self.put_px(x0 + ox, y0 + oy, rgb);
            }
        }
    }

    fn draw_pf_tile_colored_ccw(
        &mut self,
        dx: i32,
        dy: i32,
        tile_idx: usize,
        c1: [u8; 3],
        c2: [u8; 3],
        c3: [u8; 3],
    ) {
        let tile = &PF_TILES[tile_idx & 0xff];
        for r in 0..8 {
            for c in 0..8 {
                let v = tile[c * 8 + (7 - r)];
                if v != 0 {
                    let rgb = match v {
                        1 => c1,
                        2 => c2,
                        _ => c3,
                    };
                    self.put_px(dx + c as i32, dy + r as i32, rgb);
                }
            }
        }
    }

    fn render(&mut self) {
        self.framebuffer.fill(0);
        for i in (3..self.framebuffer.len()).step_by(4) {
            self.framebuffer[i] = 255;
        }

        self.render_hud();

        if self.state == GameState::Attract && !self.attract_demo_active {
            self.render_attract();
            return;
        }

        self.render_playfield();
        self.render_rocks();
        self.render_veggie();
        self.render_harpoon();
        self.render_player();
        self.render_enemies();
        self.render_popups();

        if self.state == GameState::Attract && self.attract_demo_active {
            self.fill_rect(64, 24, 96, 10, [0, 0, 0]);
            self.draw_text_centered(25, "DEMO PLAY", MASTER_PALETTE[22]);
        }

        match self.state {
            GameState::Ready => {
                let tag = if self.active_player == 0 { "PLAYER 1" } else { "PLAYER 2" };
                self.fill_rect(64, 114, 96, 26, [0, 0, 0]);
                self.draw_text_centered(118, tag, MASTER_PALETTE[20]);
                self.draw_text_centered(128, "READY!", MASTER_PALETTE[22]);
            }
            GameState::StageClear => {
                let msg = format!("ROUND {} CLEAR", self.active().round);
                self.fill_rect(48, 114, 128, 20, [0, 0, 0]);
                self.draw_text_centered(120, &msg, MASTER_PALETTE[22]);
            }
            GameState::GameOver => {
                self.fill_rect(60, 118, 104, 18, [0, 0, 0]);
                self.draw_text_centered(123, "GAME OVER", MASTER_PALETTE[17]);
            }
            GameState::HighScoreEntry => {
                self.render_high_score_entry();
            }
            _ => {}
        }
    }

    fn render_hud(&mut self) {
        let red = MASTER_PALETTE[17];
        let white = MASTER_PALETTE[21];
        let cyan = MASTER_PALETTE[20];
        let yellow = MASTER_PALETTE[22];

        self.draw_text(8, 0, "1UP", red);
        self.draw_text(72, 0, "HIGH SCORE", red);
        self.draw_text(192, 0, "2UP", red);

        let p1s = format!("{:>6}", self.players[0].score);
        let hs = format!("{:>6}", self.high_score);
        let p2s = if self.num_players == 2 {
            format!("{:>6}", self.players[1].score)
        } else {
            "      ".to_string()
        };

        let p1_col = if self.active_player == 0 && (self.frame_count / 15) % 2 == 0 {
            white
        } else {
            white
        };
        self.draw_text(0, 8, &p1s, p1_col);
        self.draw_text(88, 8, &hs, white);
        self.draw_text(176, 8, &p2s, white);

        // Bottom HUD (y = 272..287)
        let lives = self.active().lives.max(0).min(5);
        for i in 0..(lives - 1).max(0) {
            self.draw_sprite_scaled(10 + i * 14, 280, 2, 0, false, 3, 4);
        }

        // Round label & Credit/Free Play center-left
        let bottom_tag = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CR {:02}", self.credits)
        };
        self.draw_text(76, 276, &bottom_tag, if self.free_play { cyan } else { yellow });

        // Authentic stage counter flowers on bottom-right (`10` big flower, `1` small flower)
        let round = self.active().round;
        let tens = (round / 10).min(3);
        let ones = round % 10;
        let mut fx = 224 - 16;
        for _ in 0..ones.min(5) {
            self.draw_pf_tile_colored_ccw(fx, 272, 0x11, MASTER_PALETTE[17], MASTER_PALETTE[22], MASTER_PALETTE[19]);
            self.draw_pf_tile_colored_ccw(fx + 8, 272, 0x13, MASTER_PALETTE[17], MASTER_PALETTE[22], MASTER_PALETTE[19]);
            self.draw_pf_tile_colored_ccw(fx, 280, 0x10, MASTER_PALETTE[19], MASTER_PALETTE[22], MASTER_PALETTE[17]);
            self.draw_pf_tile_colored_ccw(fx + 8, 280, 0x12, MASTER_PALETTE[19], MASTER_PALETTE[22], MASTER_PALETTE[17]);
            fx -= 15;
        }
        for _ in 0..tens {
            self.draw_pf_tile_colored_ccw(fx, 272, 0x19, MASTER_PALETTE[22], MASTER_PALETTE[17], MASTER_PALETTE[19]);
            self.draw_pf_tile_colored_ccw(fx + 8, 272, 0x1b, MASTER_PALETTE[22], MASTER_PALETTE[17], MASTER_PALETTE[19]);
            self.draw_pf_tile_colored_ccw(fx, 280, 0x18, MASTER_PALETTE[19], MASTER_PALETTE[22], MASTER_PALETTE[17]);
            self.draw_pf_tile_colored_ccw(fx + 8, 280, 0x1a, MASTER_PALETTE[19], MASTER_PALETTE[22], MASTER_PALETTE[17]);
            fx -= 16;
        }
    }

    fn render_playfield(&mut self) {
        // Sky (rows 16..27) + Green/Gold surface grass strip (rows 28..31)
        self.fill_rect(0, 16, WIDTH as i32, 13, MASTER_PALETTE[29]);
        self.fill_rect(0, 29, WIDTH as i32, 3, MASTER_PALETTE[4]);
        self.fill_rect(0, 31, WIDTH as i32, 1, MASTER_PALETTE[1]);

        let dirt = &self.players[self.active_player].dirt;
        let rim = MASTER_PALETTE[26];

        for y in DIRT_TOP_Y..DIRT_BOT_Y {
            let layer = depth_layer(y);
            let (base, speck_a, speck_b) = match layer {
                0 => (MASTER_PALETTE[1], MASTER_PALETTE[3], MASTER_PALETTE[6]),
                1 => (MASTER_PALETTE[3], MASTER_PALETTE[5], MASTER_PALETTE[1]),
                2 => (MASTER_PALETTE[5], MASTER_PALETTE[7], MASTER_PALETTE[3]),
                _ => (MASTER_PALETTE[7], MASTER_PALETTE[26], MASTER_PALETTE[5]),
            };
            let row_off = y as usize * WIDTH;
            for x in 0..WIDTH as i32 {
                let idx = row_off + x as usize;
                if dirt[idx] {
                    // Subtle arcade dirt speckles using PF_TILES[0x04] pattern
                    let pf_val = PF_TILES[0x04][((y as usize & 7) * 8) + (x as usize & 7)];
                    let col = if ((x * 13 + y * 29) & 63) == 7 && pf_val == 1 {
                        speck_b
                    } else if pf_val == 1 || ((x * 7 + y * 17) & 31) == 3 {
                        speck_a
                    } else {
                        base
                    };
                    let px_idx = idx * 4;
                    self.framebuffer[px_idx] = col[0];
                    self.framebuffer[px_idx + 1] = col[1];
                    self.framebuffer[px_idx + 2] = col[2];
                } else {
                    // Draw subtle organic rim where tunnel borders solid dirt
                    let near_dirt = (x > 0 && dirt[idx - 1])
                        || (x + 1 < WIDTH as i32 && dirt[idx + 1])
                        || (y > DIRT_TOP_Y && dirt[idx - WIDTH])
                        || (y + 1 < DIRT_BOT_Y && dirt[idx + WIDTH]);
                    if near_dirt {
                        let px_idx = idx * 4;
                        self.framebuffer[px_idx] = rim[0];
                        self.framebuffer[px_idx + 1] = rim[1];
                        self.framebuffer[px_idx + 2] = rim[2];
                    }
                }
            }
        }
    }

    fn render_rocks(&mut self) {
        let rocks = self.players[self.active_player].rocks.clone();
        for (i, r) in rocks.iter().enumerate() {
            let wobble_dx = if r.state == RockState::Wobbling && (self.frame_count / 3) % 2 == 0 {
                1
            } else if r.state == RockState::Wobbling {
                -1
            } else {
                0
            };
            let sprite = match r.state {
                RockState::Resting | RockState::Wobbling | RockState::Falling => 30,
                RockState::Cracking => {
                    if r.timer > 14 {
                        31
                    } else {
                        29
                    }
                }
                RockState::Gone => continue,
            };
            let _ = i;
            self.draw_sprite_ex(r.x as i32 + wobble_dx, r.y as i32, sprite, 20, false, 0);
        }
    }

    fn render_veggie(&mut self) {
        if self.veggie.active {
            if self.veggie.timer > 100 || (self.veggie.timer / 6) % 2 == 0 {
                self.draw_sprite_ex(
                    self.veggie.x as i32,
                    self.veggie.y as i32,
                    self.veggie.sprite_idx,
                    self.veggie.pal_idx,
                    false,
                    0,
                );
            }
        }
    }

    fn render_harpoon(&mut self) {
        if !self.harpoon.active {
            return;
        }
        let sx = self.player_x as i32 + 8 + self.harpoon.dir.dx() * 6;
        let sy = self.player_y as i32 + 8 + self.harpoon.dir.dy() * 6;
        let tx = self.harpoon.x as i32;
        let ty = self.harpoon.y as i32;

        // Draw segmented arcade pump hose
        let steps = (tx - sx).abs().max((ty - sy).abs()).max(1);
        for s in 0..=steps {
            let lx = sx + (tx - sx) * s / steps;
            let ly = sy + (ty - sy) * s / steps;
            let col = if (s / 2) % 2 == 0 {
                MASTER_PALETTE[21]
            } else {
                MASTER_PALETTE[17]
            };
            self.put_px(lx, ly, col);
            if matches!(self.harpoon.dir, Dir::Left | Dir::Right) {
                self.put_px(lx, ly + 1, MASTER_PALETTE[20]);
            } else {
                self.put_px(lx + 1, ly, MASTER_PALETTE[20]);
            }
        }

        // Harpoon arrowhead
        let head = MASTER_PALETTE[22];
        self.fill_rect(tx - 1, ty - 1, 3, 3, head);
    }

    fn render_player(&mut self) {
        let px = self.player_x as i32;
        let py = self.player_y as i32;

        if self.state == GameState::PlayerDying {
            let phase = (85 - self.state_timer.min(85)) / 10;
            let sp = match phase {
                0 | 1 => 20,
                2 | 3 => 21,
                4 | 5 => 22,
                6 => 28,
                _ => 29,
            };
            self.draw_sprite_ex(px, py, sp, 0, !self.player_facing_right, 0);
            return;
        }

        let step = (self.player_anim / 6) % 2;
        let sp = if self.pump_pose_timer > 0 || self.harpoon.active {
            if step == 0 { 12 } else { 13 }
        } else if self.player_digging {
            if step == 0 { 6 } else { 7 }
        } else if self.player_moving {
            if step == 0 { 2 } else { 3 }
        } else {
            2
        };

        let (h_flip, rot) = match self.player_dir {
            Dir::Right => (false, 0),
            Dir::Left => (true, 0),
            Dir::Down => (false, 1),
            Dir::Up => (false, 2),
        };
        self.draw_sprite_ex(px, py, sp, 0, h_flip, rot);
    }

    fn render_enemies(&mut self) {
        let enemies = self.players[self.active_player].enemies.clone();
        for e in &enemies {
            if !e.active {
                continue;
            }
            let ex = e.x as i32;
            let ey = e.y as i32;
            let h_flip = e.facing_right;
            let walk_frame = (e.anim_tick / 8) % 2;

            let (base_sp, pal_idx) = match e.kind {
                EnemyKind::Pooka => (if walk_frame == 0 { 32 } else { 33 }, 1),
                EnemyKind::Fygar => {
                    let pal = if e.state == EnemyState::FirePrep && (e.anim_tick / 3) % 2 == 0 {
                        5
                    } else {
                        2
                    };
                    let sp = if matches!(e.state, EnemyState::FirePrep | EnemyState::Firing) {
                        if walk_frame == 0 { 48 } else { 49 }
                    } else if walk_frame == 0 {
                        44
                    } else {
                        45
                    };
                    (sp, pal)
                }
            };

            match e.state {
                EnemyState::Patrol | EnemyState::Fleeing | EnemyState::FirePrep => {
                    self.draw_sprite_ex(ex, ey, base_sp, pal_idx, h_flip, 0);
                }
                EnemyState::Ghost => {
                    // Ghost eyes blink smoothly as enemy phases through solid dirt
                    let ghost_sp = if walk_frame == 0 { 40 } else { 41 };
                    let ghost_pal = if e.kind == EnemyKind::Pooka { 1 } else { 2 };
                    if (e.anim_tick % 4) != 0 {
                        self.draw_sprite_ex(ex, ey, ghost_sp, ghost_pal, h_flip, 0);
                    }
                }
                EnemyState::Firing => {
                    self.draw_sprite_ex(ex, ey, base_sp, pal_idx, h_flip, 0);
                    // Draw roaring flame jet from Fygar's mouth
                    let fdir = if e.facing_right { 1 } else { -1 };
                    let flame_sp = if (e.anim_tick / 3) % 2 == 0 { 128 + 6 } else { 128 + 7 };
                    let count = (e.fire_reach / 16).max(1);
                    for s in 0..count {
                        let fx = ex + fdir * (14 + s * 14);
                        self.draw_sprite_ex(fx, ey, flame_sp, 5, e.facing_right, 0);
                    }
                }
                EnemyState::Inflated => {
                    let (num, den) = match e.inflate {
                        1 => (5, 4),
                        2 => (6, 4),
                        _ => (7, 4),
                    };
                    self.draw_sprite_scaled(ex + 8, ey + 8, base_sp, pal_idx, h_flip, num, den);
                }
                EnemyState::Popping => {
                    // Starburst pop lines
                    let burst = MASTER_PALETTE[21];
                    let cx = ex + 8;
                    let cy = ey + 8;
                    for (dx, dy) in [(-10, -10), (10, -10), (-10, 10), (10, 10), (-12, 0), (12, 0), (0, -12), (0, 12)] {
                        self.fill_rect(cx + dx - 1, cy + dy - 1, 3, 3, burst);
                    }
                }
                EnemyState::Crushed => {
                    let crush_sp = if e.kind == EnemyKind::Pooka { 34 } else { 47 };
                    self.draw_sprite_ex(ex, ey, crush_sp, pal_idx, h_flip, 0);
                }
            }
        }
    }

    fn render_popups(&mut self) {
        let popups = self.popups.clone();
        for pop in &popups {
            self.fill_rect(pop.x - 2, pop.y + 1, (pop.text.len() as i32) * 8 + 2, 9, [0, 0, 0]);
            self.draw_text(pop.x, pop.y + 2, &pop.text, pop.color);
        }
    }

    fn render_attract(&mut self) {
        let white = MASTER_PALETTE[21];
        let yellow = MASTER_PALETTE[22];
        let red = MASTER_PALETTE[17];
        let cyan = MASTER_PALETTE[20];
        let green = MASTER_PALETTE[19];

        // Blue sky header + grass strip + underground showcase
        self.fill_rect(0, 16, WIDTH as i32, 34, MASTER_PALETTE[29]);
        self.fill_rect(0, 50, WIDTH as i32, 3, MASTER_PALETTE[4]);
        self.fill_rect(0, 53, WIDTH as i32, 1, MASTER_PALETTE[1]);
        self.fill_rect(12, 56, 200, 196, MASTER_PALETTE[26]);
        self.fill_rect(14, 58, 196, 192, [8, 4, 2]);

        // Classic DIG DUG arcade title banner
        self.draw_text_centered(28, "DIG DUG", yellow);

        // Animated Dig Dug chasing Pooka & Fygar along top showcase tunnel
        let walk = (self.frame_count / 8) % 2;
        let dx = 42 + ((self.frame_count as i32 / 2) % 120);
        self.draw_sprite_ex(dx - 24, 64, if walk == 0 { 2 } else { 3 }, 0, false, 0);
        self.draw_sprite_ex(dx + 6, 64, if walk == 0 { 32 } else { 33 }, 1, false, 0);
        self.draw_sprite_ex(dx + 32, 64, if walk == 0 { 44 } else { 45 }, 2, false, 0);

        // Enemy & Scoring Legend
        self.draw_text_centered(84, "SCORING", cyan);
        self.draw_sprite_ex(24, 94, 32, 1, false, 0);
        self.draw_text(46, 98, "POOKA  200-500", white);

        self.draw_sprite_ex(24, 112, 44, 2, false, 0);
        self.draw_text(46, 116, "FYGAR  200-1000", green);

        self.draw_sprite_ex(24, 130, 30, 20, false, 0);
        self.draw_text(46, 134, "ROCK  1000-15000", yellow);

        self.draw_sprite_ex(24, 148, 192 + 20, 5, false, 0);
        self.draw_text(46, 152, "VEGGIE  400-8000", MASTER_PALETTE[20]);

        // High Scores table
        self.draw_text_centered(172, "HIGH SCORES", red);
        let top5: Vec<(String, u32, u32)> = self
            .high_scores
            .iter()
            .take(5)
            .map(|e| (e.initials.iter().collect(), e.score, e.round))
            .collect();
        for (i, (initials, score, round)) in top5.iter().enumerate() {
            let line = format!("{}. {}  {:>6} R{}", i + 1, initials, score, round);
            let col = if i == 0 { yellow } else { white };
            self.draw_text(28, 184 + (i as i32) * 12, &line, col);
        }

        // Start Prompt
        let blink = (self.frame_count / 24) % 2 == 0;
        if self.free_play {
            if blink {
                self.draw_text_centered(256, "PRESS 1P OR 2P START", cyan);
            }
        } else if self.credits == 0 {
            if blink {
                self.draw_text_centered(256, "INSERT COIN", yellow);
            }
        } else {
            if blink {
                self.draw_text_centered(256, "PRESS 1P OR 2P START", white);
            }
        }
    }

    fn render_high_score_entry(&mut self) {
        self.fill_rect(24, 96, 176, 86, [0, 0, 0]);
        self.draw_text_centered(104, "NEW HIGH SCORE!", MASTER_PALETTE[22]);
        self.draw_text_centered(118, "ENTER INITIALS", MASTER_PALETTE[20]);
        for i in 0..3 {
            let ch = self.hs_initials[i];
            let x = 88 + (i as i32) * 20;
            let col = if i == self.hs_cursor {
                MASTER_PALETTE[17]
            } else {
                MASTER_PALETTE[21]
            };
            self.draw_char(x, 140, ch, col);
            if i == self.hs_cursor && (self.frame_count / 10) % 2 == 0 {
                self.fill_rect(x, 150, 8, 2, MASTER_PALETTE[22]);
            }
        }
        self.draw_text_centered(162, "PUMP TO CONFIRM", MASTER_PALETTE[21]);
    }
}

pub fn depth_layer(y: i32) -> usize {
    if y < 80 {
        0
    } else if y < 144 {
        1
    } else if y < 208 {
        2
    } else {
        3
    }
}

impl Default for DigDugGame {
    fn default() -> Self {
        Self::new(true)
    }
}
