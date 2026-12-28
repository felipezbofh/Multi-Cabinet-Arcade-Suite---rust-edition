#![allow(dead_code, unused_imports, clippy::all)]
use crate::mspacman_ref::assets::{MASTER_PALETTE, PALETTES, SPRITES_16, TILES_8X8};
use crate::mspacman_ref::audio::{MsPacAudio, SAMPLES_PER_FRAME};

pub const WIDTH: usize = 224;
pub const HEIGHT: usize = 288;
pub const COLS: usize = 28;
pub const MAZE_ROWS: usize = 31;
pub const MAZE_Y_OFFSET: i32 = 24; // Top 3 tile rows = HUD (y=0..23), maze = y=24..271, bottom HUD = y=272..287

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
    EatPause,
    PlayerDying,
    LevelFlash,
    HighScoreEntry,
    GameOver,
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
pub enum Tile {
    Wall,
    Gate,
    Empty,
    Dot,
    Energizer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GhostMode {
    InHouse,
    LeavingHouse,
    Scatter,
    Chase,
    Frightened,
    Eaten,
}

#[derive(Clone, Debug)]
pub struct Ghost {
    pub id: usize, // 0=Blinky, 1=Pinky, 2=Inky, 3=Sue
    pub x: f32,
    pub y: f32,
    pub dir: Dir,
    pub mode: GhostMode,
    pub house_timer: u16,
    pub last_tile: (i32, i32),
}

#[derive(Clone, Debug)]
pub struct MovingFruit {
    pub active: bool,
    pub sprite_idx: usize,
    pub pal_idx: usize,
    pub points: u32,
    pub x: f32,
    pub y: f32,
    pub dir: Dir,
    pub steps_left: u16,
    pub bounce_phase: u16,
    pub last_tile: (i32, i32),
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
}

#[derive(Clone, Debug)]
pub struct PlayerProgress {
    pub score: u32,
    pub lives: i32,
    pub level: u32,
    pub next_extra_life: u32,
    pub maze_idx: usize,
    pub grid: Vec<Tile>,
    pub dots_total: u16,
    pub dots_eaten: u16,
    pub fruit_spawned_count: u8,
}

pub struct MazePalette {
    pub border: [u8; 3],
    pub fill: [u8; 3],
    pub dot: [u8; 3],
}

pub const MAZE_PALETTES: [MazePalette; 4] = [
    // Maze 1 (Lv 1-2): Iconic Ms. Pac-Man Pink walls with Red outer trim
    MazePalette {
        border: [255, 64, 110],
        fill: [255, 176, 176],
        dot: [255, 224, 192],
    },
    // Maze 2 (Lv 3-5): Cyan/Sky Blue walls with crisp Pale Cyan border
    MazePalette {
        border: [190, 238, 255],
        fill: [64, 168, 255],
        dot: [255, 255, 160],
    },
    // Maze 3 (Lv 6-9): Warm Orange/Gold walls
    MazePalette {
        border: [255, 196, 96],
        fill: [222, 118, 48],
        dot: [255, 240, 210],
    },
    // Maze 4 (Lv 10+): Deep Royal Blue walls with Cyan trim
    MazePalette {
        border: [110, 180, 255],
        fill: [33, 52, 224],
        dot: [255, 210, 170],
    },
];

// 4 exact 28x31 Ms. Pac-Man arcade maze layouts decoded from ROM u6:
// '#' = wall, '-' = ghost gate, '.' = dot, 'O' = energizer, ' ' = empty/house/tunnel
// Maze 1 (Pink, Lv 1-2): Open top center, recessed outer alcoves, warp tunnels rows 8 & 17
const MAZE_1: [&str; 31] = [
    "############################",
    "#......##..........##......#",
    "#O####.##.########.##.####O#",
    "#.####.##.########.##.####.#",
    "#..........................#",
    "###.##.#####.##.#####.##.###",
    "  #.##.#####.##.#####.##.#  ",
    "###.##.#####.##.#####.##.###",
    "    ##.......##.......##    ",
    "###.#####.########.#####.###",
    "  #.#####.########.#####.#  ",
    "  #......          ......#  ",
    "  #.##### ###--### #####.#  ",
    "  #.##### #      # #####.#  ",
    "  #.##... #      # ...##.#  ",
    "  #.##.## #      # ##.##.#  ",
    "###.##.## ######## ##.##.###",
    "    ...##          ##...    ",
    "###.########.##.########.###",
    "  #.########.##.########.#  ",
    "  #..........##..........#  ",
    "  #.#####.########.#####.#  ",
    "###.#####.########.#####.###",
    "#............  ............#",
    "#.####.#####.##.#####.####.#",
    "#.####.#####.##.#####.####.#",
    "#.####.##....##....##.####.#",
    "#O####.##.########.##.####O#",
    "#.####.##.########.##.####.#",
    "#..........................#",
    "############################",
];

// Maze 2 (Cyan, Lv 3-5): High warp tunnel row 1 & low warp tunnel row 23
const MAZE_2: [&str; 31] = [
    "############################",
    "    ...##..........##...    ",
    "######.##.########.##.######",
    "######.##.########.##.######",
    "#O...........##...........O#",
    "#.#######.##.##.##.#######.#",
    "#.#######.##.##.##.#######.#",
    "#.##......##.##.##......##.#",
    "#.##.####.##....##.####.##.#",
    "#.##.####.########.####.##.#",
    "#......##.########.##......#",
    "######.##          ##.######",
    "######.## ###--### ##.######",
    "#......## #      # ##......#",
    "#.####.## #      # ##.####.#",
    "#.####... #      # ...####.#",
    "#...##.## ######## ##.##...#",
    "###.##.##          ##.##.###",
    "  #.##.####.####.####.##.#  ",
    "  #.##.####.####.####.##.#  ",
    "  #.........####.........#  ",
    "  #.#######.####.#######.#  ",
    "###.#######.####.#######.###",
    "    ...##....  ....##...    ",
    "###.##.##.########.##.##.###",
    "###.##.##.########.##.##.###",
    "#O..##.......##.......##..O#",
    "#.####.#####.##.#####.####.#",
    "#.####.#####.##.#####.####.#",
    "#..........................#",
    "############################",
];

// Maze 3 (Orange, Lv 6-9): Single warp tunnel row 9
const MAZE_3: [&str; 31] = [
    "############################",
    "#.........##....##.........#",
    "#.#######.##.##.##.#######.#",
    "#O#######.##.##.##.#######O#",
    "#.##.........##.........##.#",
    "#.##.##.####.##.####.##.##.#",
    "#....##.####.##.####.##....#",
    "####.##.####.##.####.##.####",
    "####.##..............##.####",
    "    .####.########.####.    ",
    "#.##.####.########.####.##.#",
    "#.##.....          .....##.#",
    "#.####.## ###--### ##.####.#",
    "#.####.## #      # ##.####.#",
    "#......## #      # ##......#",
    "#.##.#### #      # ####.##.#",
    "#.##.#### ######## ####.##.#",
    "#.##.....          .....##.#",
    "#.####.#####.##.#####.####.#",
    "#.####.#####.##.#####.####.#",
    "#......##....##....##......#",
    "###.##.##.########.##.##.###",
    "###.##.##.########.##.##.###",
    "#O..##.......  .......##..O#",
    "#.####.#####.##.#####.####.#",
    "#.####.#####.##.#####.####.#",
    "#......##....##....##......#",
    "#.####.##.########.##.####.#",
    "#.####.##.########.##.####.#",
    "#......##..........##......#",
    "############################",
];

// Maze 4 (Royal Blue, Lv 10+): Twin central warp tunnels rows 13 & 16
const MAZE_4: [&str; 31] = [
    "############################",
    "#..........................#",
    "#.##.####.########.####.##.#",
    "#O##.####.########.####.##O#",
    "#.##.####.##....##.####.##.#",
    "#.##......##.##.##......##.#",
    "#.####.##.##.##.##.##.####.#",
    "#.####.##.##.##.##.##.####.#",
    "#......##....##....##......#",
    "###.########.##.########.###",
    "  #.########.##.########.#  ",
    "  #....##          ##....#  ",
    "###.##.## ###--### ##.##.###",
    "    ##.## #      # ##.##    ",
    "######... #      # ...######",
    "######.## #      # ##.######",
    "    ##.## ######## ##.##    ",
    "###.##.##          ##.##.###",
    "  #....#####.##.#####....#  ",
    "  #.##.#####.##.#####.##.#  ",
    "  #.##.......##.......##.#  ",
    "  #.#####.##.##.##.#####.#  ",
    "###.#####.##.##.##.#####.###",
    "#.........##.  .##.........#",
    "#.####.##.########.##.####.#",
    "#.####.##.########.##.####.#",
    "#.##...##..........##...##.#",
    "#O##.#######.##.#######.##O#",
    "#.##.#######.##.#######.##.#",
    "#............##............#",
    "############################",
];

fn maze_index_for_level(level: u32) -> usize {
    match level {
        1 | 2 => 0,
        3..=5 => 1,
        6..=9 => 2,
        _ => if ((level - 10) / 4) % 2 == 0 { 3 } else { 2 },
    }
}

fn fruit_for_level(level: u32, rand_val: u64) -> (usize, usize, u32) {
    // Returns (sprite_idx, pal_idx, points)
    let table: [(usize, usize, u32); 7] = [
        (0, 20, 100),  // Cherry
        (1, 18, 200),  // Strawberry
        (2, 21, 500),  // Orange
        (3, 20, 700),  // Pretzel
        (4, 18, 1000), // Apple
        (5, 23, 2000), // Pear
        (6, 22, 5000), // Banana
    ];
    let idx = if level <= 7 {
        (level - 1) as usize
    } else {
        (rand_val as usize) % table.len()
    };
    table[idx]
}

fn build_maze(maze_idx: usize) -> (Vec<Tile>, u16) {
    let layout = match maze_idx % 4 {
        0 => &MAZE_1,
        1 => &MAZE_2,
        2 => &MAZE_3,
        _ => &MAZE_4,
    };
    let mut grid = Vec::with_capacity(COLS * MAZE_ROWS);
    let mut dots = 0_u16;
    for row in layout {
        for ch in row.chars() {
            let t = match ch {
                '#' => Tile::Wall,
                '-' => Tile::Gate,
                '.' => {
                    dots += 1;
                    Tile::Dot
                }
                'O' => {
                    dots += 1;
                    Tile::Energizer
                }
                _ => Tile::Empty,
            };
            grid.push(t);
        }
    }
    (grid, dots)
}

fn new_player_progress() -> PlayerProgress {
    let (grid, dots_total) = build_maze(0);
    PlayerProgress {
        score: 0,
        lives: 3,
        level: 1,
        next_extra_life: 10_000,
        maze_idx: 0,
        grid,
        dots_total,
        dots_eaten: 0,
        fruit_spawned_count: 0,
    }
}

fn initial_ghosts() -> [Ghost; 4] {
    [
        // Blinky starts directly outside Ghost House (row 11)
        Ghost {
            id: 0,
            x: 13.5 * 8.0,
            y: 11.0 * 8.0 + 4.0,
            dir: Dir::Left,
            mode: GhostMode::Scatter,
            house_timer: 0,
            last_tile: (-1, -1),
        },
        // Pinky inside center (row 14)
        Ghost {
            id: 1,
            x: 13.5 * 8.0,
            y: 14.0 * 8.0 + 4.0,
            dir: Dir::Up,
            mode: GhostMode::InHouse,
            house_timer: 30,
            last_tile: (-1, -1),
        },
        // Inky inside left
        Ghost {
            id: 2,
            x: 11.5 * 8.0,
            y: 14.0 * 8.0 + 4.0,
            dir: Dir::Up,
            mode: GhostMode::InHouse,
            house_timer: 120,
            last_tile: (-1, -1),
        },
        // Sue inside right
        Ghost {
            id: 3,
            x: 15.5 * 8.0,
            y: 14.0 * 8.0 + 4.0,
            dir: Dir::Up,
            mode: GhostMode::InHouse,
            house_timer: 220,
            last_tile: (-1, -1),
        },
    ]
}

pub struct MsPacManGame {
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
    pub ms_x: f32,
    pub ms_y: f32,
    pub ms_dir: Dir,
    pub ms_next_dir: Dir,
    pub ms_anim: u16,
    pub ghosts: [Ghost; 4],
    pub fright_timer: u16,
    pub ghost_combo: u32,
    pub scatter_timer: u16,
    pub is_scatter: bool,
    pub fruit: MovingFruit,
    pub popups: Vec<ScorePopup>,

    pub state_timer: u16,
    pub attract_phase: u8,
    pub attract_timer: u16,
    pub frame_count: u64,
    pub rng_state: u64,

    pub prev_coin1: bool,
    pub prev_coin2: bool,
    pub prev_start1: bool,
    pub prev_start2: bool,
    pub prev_up: bool,
    pub prev_down: bool,
    pub prev_left: bool,
    pub prev_right: bool,
    pub prev_action: bool,

    pub audio: MsPacAudio,
    pub last_audio_samples: Vec<f32>,
    pub framebuffer: [u8; WIDTH * HEIGHT * 4],
}

impl MsPacManGame {
    pub fn new(free_play: bool) -> Self {
        let high_scores = vec![
            HighScoreEntry { initials: ['M', 'S', 'P'], score: 24_000, level: 5 },
            HighScoreEntry { initials: ['S', 'U', 'E'], score: 18_500, level: 4 },
            HighScoreEntry { initials: ['I', 'N', 'K'], score: 14_000, level: 3 },
            HighScoreEntry { initials: ['P', 'N', 'K'], score: 10_500, level: 2 },
            HighScoreEntry { initials: ['B', 'L', 'K'], score: 7_000, level: 1 },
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
            ms_x: 13.5 * 8.0,
            ms_y: 23.0 * 8.0 + 4.0,
            ms_dir: Dir::Left,
            ms_next_dir: Dir::Left,
            ms_anim: 0,
            ghosts: initial_ghosts(),
            fright_timer: 0,
            ghost_combo: 0,
            scatter_timer: 420,
            is_scatter: true,
            fruit: MovingFruit {
                active: false,
                sprite_idx: 0,
                pal_idx: 20,
                points: 100,
                x: 0.0,
                y: 0.0,
                dir: Dir::Right,
                steps_left: 0,
                bounce_phase: 0,
                last_tile: (-1, -1),
            },
            popups: Vec::new(),
            state_timer: 0,
            attract_phase: 0,
            attract_timer: 0,
            frame_count: 0,
            rng_state: 0x1981_4D53_5041,
            prev_coin1: false,
            prev_coin2: false,
            prev_start1: false,
            prev_start2: false,
            prev_up: false,
            prev_down: false,
            prev_left: false,
            prev_right: false,
            prev_action: false,
            audio: MsPacAudio::new(),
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
        let mut extra = false;
        {
            let p = &mut self.players[self.active_player];
            p.score = p.score.saturating_add(pts);
            if p.score >= p.next_extra_life {
                p.lives += 1;
                p.next_extra_life = u32::MAX; // Arcade default: 1 extra life at 10,000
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

    fn spawn_actors_for_active(&mut self) {
        self.ms_x = 13.5 * 8.0;
        self.ms_y = 23.0 * 8.0 + 4.0;
        self.ms_dir = Dir::Left;
        self.ms_next_dir = Dir::Left;
        self.ms_anim = 0;

        self.ghosts = initial_ghosts();
        self.fright_timer = 0;
        self.ghost_combo = 0;
        self.scatter_timer = 420;
        self.is_scatter = true;
        self.fruit.active = false;
        self.popups.clear();
    }

    fn start_game(&mut self, count: usize) {
        self.num_players = count.clamp(1, 2);
        self.active_player = 0;
        self.players = [new_player_progress(), new_player_progress()];
        self.spawn_actors_for_active();
        self.state = GameState::Ready;
        self.state_timer = 155;
        self.audio.play_start_jingle();
    }

    fn tile_at(&self, col: i32, row: i32) -> Tile {
        if row < 0 || row >= MAZE_ROWS as i32 {
            return Tile::Wall;
        }
        let c = col.rem_euclid(COLS as i32) as usize;
        self.players[self.active_player].grid[row as usize * COLS + c]
    }

    fn can_pass(&self, col: i32, row: i32, allow_gate: bool) -> bool {
        match self.tile_at(col, row) {
            Tile::Wall => false,
            Tile::Gate => allow_gate,
            _ => true,
        }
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
            GameState::EatPause => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Playing;
                }
            }
            GameState::Playing => {
                if u {
                    self.ms_next_dir = Dir::Up;
                } else if d {
                    self.ms_next_dir = Dir::Down;
                } else if l {
                    self.ms_next_dir = Dir::Left;
                } else if r {
                    self.ms_next_dir = Dir::Right;
                }
                self.update_playing();
            }
            GameState::PlayerDying => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.finish_death();
                }
            }
            GameState::LevelFlash => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    let next_lv = self.players[self.active_player].level + 1;
                    let m_idx = maze_index_for_level(next_lv);
                    let (grid, dots_total) = build_maze(m_idx);
                    {
                        let p = &mut self.players[self.active_player];
                        p.level = next_lv;
                        p.maze_idx = m_idx;
                        p.grid = grid;
                        p.dots_total = dots_total;
                        p.dots_eaten = 0;
                        p.fruit_spawned_count = 0;
                    }
                    self.spawn_actors_for_active();
                    self.state = GameState::Ready;
                    self.state_timer = 110;
                    self.audio.play_start_jingle();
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
                    self.attract_phase = 0;
                    self.attract_timer = 0;
                }
            }
        }

        let p = &self.players[self.active_player];
        let dots_ratio = 1.0 - (p.dots_eaten as f32 / p.dots_total.max(1) as f32);
        let eyes = self.ghosts.iter().any(|g| g.mode == GhostMode::Eaten);
        let fright = self.fright_timer > 0;
        self.last_audio_samples =
            self.audio
                .step_frame(self.state == GameState::Playing, fright, eyes, dots_ratio);
        self.render();
    }

    fn step_attract(&mut self) {
        self.attract_timer = self.attract_timer.wrapping_add(1);
        match self.attract_phase {
            0 => {
                // MAME marquee parade: 4 ghosts + Ms. Pac-Man march in
                if self.attract_timer >= 540 {
                    self.attract_phase = 1;
                    self.attract_timer = 0;
                    self.active_player = 0;
                    self.players[0] = new_player_progress();
                    self.spawn_actors_for_active();
                }
            }
            1 => {
                // Live animated maze demo (AI-controlled, silent)
                self.ms_next_dir = self.choose_demo_ai_dir();
                let saved_muted = self.audio.muted;
                let saved_hi = self.high_score;
                self.audio.muted = true;
                self.update_playing();
                self.audio.stop_all();
                self.audio.muted = saved_muted;
                self.high_score = saved_hi;
                if self.attract_timer >= 480 || self.state != GameState::Attract {
                    self.state = GameState::Attract;
                    self.attract_phase = 2;
                    self.attract_timer = 0;
                    self.players[0] = new_player_progress();
                    self.spawn_actors_for_active();
                }
            }
            _ => {
                // High Scores & Fruit Points screen
                if self.attract_timer >= 300 {
                    self.attract_phase = 0;
                    self.attract_timer = 0;
                }
            }
        }
    }

    fn choose_demo_ai_dir(&self) -> Dir {
        let col = (self.ms_x / 8.0).floor() as i32;
        let row = (self.ms_y / 8.0).floor() as i32;
        let mut best_dir = self.ms_dir;
        let mut best_score = i32::MIN;
        for d in [Dir::Up, Dir::Left, Dir::Down, Dir::Right] {
            if d == self.ms_dir.opp() {
                continue;
            }
            let nc = col + d.dx();
            let nr = row + d.dy();
            if !self.can_pass(nc, nr, false) {
                continue;
            }
            let mut s = ((self.frame_count as i32 + nc * 7 + nr * 13) % 5) - 2;
            match self.tile_at(nc, nr) {
                Tile::Dot => s += 25,
                Tile::Energizer => s += 45,
                _ => {}
            }
            for g in &self.ghosts {
                if matches!(g.mode, GhostMode::InHouse | GhostMode::LeavingHouse | GhostMode::Eaten) {
                    continue;
                }
                let gc = (g.x / 8.0).floor() as i32;
                let gr = (g.y / 8.0).floor() as i32;
                let dist = (gc - nc).abs() + (gr - nr).abs();
                if g.mode == GhostMode::Frightened && dist <= 6 {
                    s += (7 - dist) * 20;
                } else if dist <= 5 {
                    s -= (6 - dist) * 28;
                }
            }
            if s > best_score {
                best_score = s;
                best_dir = d;
            }
        }
        best_dir
    }

    fn update_playing(&mut self) {
        for pop in &mut self.popups {
            pop.timer = pop.timer.saturating_sub(1);
        }
        self.popups.retain(|p| p.timer > 0);

        if self.fright_timer > 0 {
            self.fright_timer -= 1;
            if self.fright_timer == 0 {
                for g in &mut self.ghosts {
                    if g.mode == GhostMode::Frightened {
                        g.mode = if self.is_scatter { GhostMode::Scatter } else { GhostMode::Chase };
                    }
                }
            }
        } else if self.scatter_timer > 0 {
            self.scatter_timer -= 1;
        } else {
            self.is_scatter = !self.is_scatter;
            self.scatter_timer = if self.is_scatter { 360 } else { 1100 };
            for g in &mut self.ghosts {
                if matches!(g.mode, GhostMode::Scatter | GhostMode::Chase) {
                    g.mode = if self.is_scatter { GhostMode::Scatter } else { GhostMode::Chase };
                    g.dir = g.dir.opp();
                    g.last_tile = (-1, -1);
                }
            }
        }

        self.move_ms_pacman();
        self.update_fruit();
        self.update_ghosts();
        self.check_collisions();
    }

    fn move_ms_pacman(&mut self) {
        let level = self.players[self.active_player].level;
        let speed = (1.18 + (level.min(6) as f32) * 0.04).min(1.42);

        let col = (self.ms_x / 8.0).floor() as i32;
        let row = (self.ms_y / 8.0).floor() as i32;
        let cx = col as f32 * 8.0 + 4.0;
        let cy = row as f32 * 8.0 + 4.0;

        // Allow immediate 180-degree reversal or smooth 90-degree corner turn
        if self.ms_next_dir == self.ms_dir.opp() {
            self.ms_dir = self.ms_next_dir;
        } else if self.ms_next_dir != self.ms_dir
            && (self.ms_x - cx).abs() < 2.2
            && (self.ms_y - cy).abs() < 2.2
        {
            let nc = col + self.ms_next_dir.dx();
            let nr = row + self.ms_next_dir.dy();
            if self.can_pass(nc, nr, false) {
                self.ms_dir = self.ms_next_dir;
                self.ms_x = cx;
                self.ms_y = cy;
            }
        }

        let ahead_c = col + self.ms_dir.dx();
        let ahead_r = row + self.ms_dir.dy();
        let blocked = !self.can_pass(ahead_c, ahead_r, false);

        let mut moved = false;
        if blocked {
            // Slide smoothly up to center of current tile
            if matches!(self.ms_dir, Dir::Left | Dir::Right) {
                let dx = cx - self.ms_x;
                if dx.abs() > 0.2 {
                    self.ms_x += dx.signum() * dx.abs().min(speed);
                    moved = true;
                } else {
                    self.ms_x = cx;
                }
            } else {
                let dy = cy - self.ms_y;
                if dy.abs() > 0.2 {
                    self.ms_y += dy.signum() * dy.abs().min(speed);
                    moved = true;
                } else {
                    self.ms_y = cy;
                }
            }
        } else {
            self.ms_x += self.ms_dir.dx() as f32 * speed;
            self.ms_y += self.ms_dir.dy() as f32 * speed;
            // Gentle orthogonal centering
            if matches!(self.ms_dir, Dir::Left | Dir::Right) {
                self.ms_y += (cy - self.ms_y) * 0.35;
            } else {
                self.ms_x += (cx - self.ms_x) * 0.35;
            }
            moved = true;
        }

        // Side tunnel wrap-around
        if self.ms_x < -4.0 {
            self.ms_x += WIDTH as f32 + 8.0;
        } else if self.ms_x > WIDTH as f32 + 4.0 {
            self.ms_x -= WIDTH as f32 + 8.0;
        }

        if moved {
            self.ms_anim = self.ms_anim.wrapping_add(1);
        }

        // Eat dot / energizer at current tile
        let ec = ((self.ms_x / 8.0).floor() as i32).clamp(0, COLS as i32 - 1) as usize;
        let er = ((self.ms_y / 8.0).floor() as i32).clamp(0, MAZE_ROWS as i32 - 1) as usize;
        let idx = er * COLS + ec;
        let tile = self.players[self.active_player].grid[idx];
        match tile {
            Tile::Dot => {
                self.players[self.active_player].grid[idx] = Tile::Empty;
                self.players[self.active_player].dots_eaten += 1;
                self.add_score(10);
                self.audio.play_eat_dot();
                self.maybe_spawn_fruit();
            }
            Tile::Energizer => {
                self.players[self.active_player].grid[idx] = Tile::Empty;
                self.players[self.active_player].dots_eaten += 1;
                self.add_score(50);
                self.audio.play_eat_dot();
                let lv = self.players[self.active_player].level;
                self.fright_timer = 360_u16.saturating_sub((lv as u16).saturating_mul(32)).max(90);
                self.ghost_combo = 0;
                for g in &mut self.ghosts {
                    if matches!(g.mode, GhostMode::Scatter | GhostMode::Chase | GhostMode::Frightened) {
                        g.mode = GhostMode::Frightened;
                        g.dir = g.dir.opp();
                        g.last_tile = (-1, -1);
                    }
                }
                self.maybe_spawn_fruit();
            }
            _ => {}
        }

        let p = &self.players[self.active_player];
        if p.dots_eaten >= p.dots_total {
            self.state = GameState::LevelFlash;
            self.state_timer = 110;
            self.fruit.active = false;
        }
    }

    fn maybe_spawn_fruit(&mut self) {
        let (eaten, spawned, lv, maze_idx) = {
            let p = &self.players[self.active_player];
            (p.dots_eaten, p.fruit_spawned_count, p.level, p.maze_idx)
        };
        let trigger = (spawned == 0 && eaten >= 64) || (spawned == 1 && eaten >= 176);
        if trigger && !self.fruit.active {
            self.players[self.active_player].fruit_spawned_count += 1;
            let r = self.next_rand();
            let (sp, pal, pts) = fruit_for_level(lv, r);
            let tunnel_row = match maze_idx {
                0 => if (r & 2) == 0 { 8 } else { 17 },
                1 => if (r & 2) == 0 { 1 } else { 23 },
                2 => 9,
                _ => if (r & 2) == 0 { 13 } else { 16 },
            };
            let from_left = (r % 2) == 0;
            self.fruit = MovingFruit {
                active: true,
                sprite_idx: sp,
                pal_idx: pal,
                points: pts,
                x: if from_left { 4.0 } else { WIDTH as f32 - 4.0 },
                y: tunnel_row as f32 * 8.0 + 4.0,
                dir: if from_left { Dir::Right } else { Dir::Left },
                steps_left: 520,
                bounce_phase: 0,
                last_tile: (-1, -1),
            };
        }
    }

    fn update_fruit(&mut self) {
        if !self.fruit.active {
            return;
        }
        self.fruit.bounce_phase = self.fruit.bounce_phase.wrapping_add(1);
        if (self.fruit.bounce_phase % 18) == 0 {
            self.audio.play_fruit_bounce();
        }
        if self.fruit.steps_left == 0 {
            self.fruit.active = false;
            return;
        }
        self.fruit.steps_left -= 1;

        let spd = 0.65_f32;
        let col = (self.fruit.x / 8.0).floor() as i32;
        let row = (self.fruit.y / 8.0).floor() as i32;
        let cx = col as f32 * 8.0 + 4.0;
        let cy = row as f32 * 8.0 + 4.0;

        let at_center = (self.fruit.x - cx).abs() <= 1.0 && (self.fruit.y - cy).abs() <= 1.0;
        let blocked_ahead = !self.can_pass(col + self.fruit.dir.dx(), row + self.fruit.dir.dy(), false);
        if at_center && ((col, row) != self.fruit.last_tile || blocked_ahead) {
            let dirs = [Dir::Up, Dir::Left, Dir::Down, Dir::Right];
            let mut valid: Vec<Dir> = dirs
                .into_iter()
                .filter(|&d| d != self.fruit.dir.opp() && self.can_pass(col + d.dx(), row + d.dy(), false))
                .collect();
            if valid.is_empty() {
                valid.push(self.fruit.dir.opp());
            }
            let r = (self.next_rand() as usize) % valid.len();
            self.fruit.dir = valid[r];
            self.fruit.x = cx;
            self.fruit.y = cy;
            self.fruit.last_tile = (col, row);
        }
        self.fruit.x += self.fruit.dir.dx() as f32 * spd;
        self.fruit.y += self.fruit.dir.dy() as f32 * spd;
        if matches!(self.fruit.dir, Dir::Left | Dir::Right) {
            self.fruit.y = cy;
        } else {
            self.fruit.x = cx;
        }
        if self.fruit.x < -6.0 || self.fruit.x > WIDTH as f32 + 6.0 {
            self.fruit.active = false;
        }
    }

    fn update_ghosts(&mut self) {
        let level = self.players[self.active_player].level;
        let base_spd = (1.05 + (level.min(7) as f32) * 0.045).min(1.36);
        let house_exit_y = 11.0 * 8.0 + 4.0;
        let house_center_x = 13.5 * 8.0;
        let ms_col = (self.ms_x / 8.0).floor() as i32;
        let ms_row = (self.ms_y / 8.0).floor() as i32;
        let blinky_x = self.ghosts[0].x;
        let blinky_y = self.ghosts[0].y;

        for idx in 0..4 {
            let r = self.next_rand();
            let mut g = self.ghosts[idx].clone();

            match g.mode {
                GhostMode::InHouse => {
                    if g.house_timer > 0 {
                        g.house_timer -= 1;
                    } else {
                        g.mode = GhostMode::LeavingHouse;
                    }
                }
                GhostMode::LeavingHouse => {
                    let dx = house_center_x - g.x;
                    if dx.abs() > 1.0 {
                        g.x += dx.signum() * 0.85;
                    } else {
                        g.x = house_center_x;
                        if g.y > house_exit_y {
                            g.y -= 0.85;
                        } else {
                            g.y = house_exit_y;
                            g.dir = Dir::Left;
                            g.last_tile = (-1, -1);
                            g.mode = if self.fright_timer > 0 {
                                GhostMode::Frightened
                            } else if self.is_scatter {
                                GhostMode::Scatter
                            } else {
                                GhostMode::Chase
                            };
                        }
                    }
                }
                _ => {
                    let spd = match g.mode {
                        GhostMode::Frightened => base_spd * 0.62,
                        GhostMode::Eaten => 2.2,
                        _ => base_spd,
                    };

                    let col = (g.x / 8.0).floor() as i32;
                    let row = (g.y / 8.0).floor() as i32;
                    let cx = col as f32 * 8.0 + 4.0;
                    let cy = row as f32 * 8.0 + 4.0;

                    if g.mode == GhostMode::Eaten
                        && (g.x - house_center_x).abs() < 6.0
                        && (g.y - house_exit_y).abs() < 6.0
                    {
                        g.x = house_center_x;
                        g.y = 14.0 * 8.0 + 4.0;
                        g.last_tile = (-1, -1);
                        g.mode = GhostMode::LeavingHouse;
                        self.ghosts[idx] = g;
                        continue;
                    }

                    let snap_tol = (spd * 0.75).max(1.25);
                    let at_center = (g.x - cx).abs() <= snap_tol && (g.y - cy).abs() <= snap_tol;
                    let blocked_ahead = !self.can_pass(col + g.dir.dx(), row + g.dir.dy(), false);

                    if at_center && ((col, row) != g.last_tile || blocked_ahead) {
                        let dirs = [Dir::Up, Dir::Left, Dir::Down, Dir::Right];
                        let valid: Vec<Dir> = dirs
                            .into_iter()
                            .filter(|&d| d != g.dir.opp() && self.can_pass(col + d.dx(), row + d.dy(), false))
                            .collect();

                        if !valid.is_empty() {
                            if g.mode == GhostMode::Frightened {
                                g.dir = valid[(r as usize) % valid.len()];
                            } else {
                                let (tx, ty) = match g.mode {
                                    GhostMode::Eaten => (13, 11),
                                    GhostMode::Scatter => {
                                        // Ms. Pac-Man semi-random scatter corners
                                        if (r % 3) == 0 {
                                            (((r / 3) % 28) as i32, ((r / 9) % 31) as i32)
                                        } else {
                                            match g.id {
                                                0 => (25, 0),
                                                1 => (2, 0),
                                                2 => (27, 30),
                                                _ => (0, 30),
                                            }
                                        }
                                    }
                                    _ => match g.id {
                                        0 => (ms_col, ms_row), // Blinky direct chase
                                        1 => (ms_col + self.ms_dir.dx() * 4, ms_row + self.ms_dir.dy() * 4), // Pinky ambush
                                        2 => {
                                            let ax = ms_col + self.ms_dir.dx() * 2;
                                            let ay = ms_row + self.ms_dir.dy() * 2;
                                            (ax * 2 - (blinky_x / 8.0) as i32, ay * 2 - (blinky_y / 8.0) as i32)
                                        }
                                        _ => {
                                            // Sue: chases if far, retreats to bottom-left if close
                                            let dist2 = (col - ms_col).pow(2) + (row - ms_row).pow(2);
                                            if dist2 > 64 { (ms_col, ms_row) } else { (0, 30) }
                                        }
                                    },
                                };
                                let best = *valid
                                    .iter()
                                    .min_by_key(|&&d| {
                                        let nc = col + d.dx();
                                        let nr = row + d.dy();
                                        (nc - tx).pow(2) + (nr - ty).pow(2)
                                    })
                                    .unwrap();
                                g.dir = best;
                            }
                            g.x = cx;
                            g.y = cy;
                            g.last_tile = (col, row);
                        } else {
                            g.dir = g.dir.opp();
                            g.x = cx;
                            g.y = cy;
                            g.last_tile = (col, row);
                        }
                    }

                    g.x += g.dir.dx() as f32 * spd;
                    g.y += g.dir.dy() as f32 * spd;
                    if matches!(g.dir, Dir::Left | Dir::Right) {
                        g.y = cy;
                    } else {
                        g.x = cx;
                    }
                    if g.x < -4.0 {
                        g.x += WIDTH as f32 + 8.0;
                        g.last_tile = (-1, -1);
                    } else if g.x > WIDTH as f32 + 4.0 {
                        g.x -= WIDTH as f32 + 8.0;
                        g.last_tile = (-1, -1);
                    }
                }
            }

            self.ghosts[idx] = g;
        }
    }

    fn check_collisions(&mut self) {
        // Fruit pickup
        if self.fruit.active && (self.ms_x - self.fruit.x).abs() < 9.0 && (self.ms_y - self.fruit.y).abs() < 9.0 {
            let pts = self.fruit.points;
            let fx = self.fruit.x as i32 - 8;
            let fy = self.fruit.y as i32 + MAZE_Y_OFFSET - 4;
            self.fruit.active = false;
            self.add_score(pts);
            self.audio.play_eat_fruit();
            self.popups.push(ScorePopup {
                x: fx,
                y: fy,
                text: pts.to_string(),
                timer: 50,
                color: MASTER_PALETTE[3],
            });
        }

        // Ghost collisions
        let mut eat_idx: Option<usize> = None;
        let mut killed = false;
        for (i, g) in self.ghosts.iter().enumerate() {
            if matches!(g.mode, GhostMode::InHouse | GhostMode::LeavingHouse | GhostMode::Eaten) {
                continue;
            }
            if (self.ms_x - g.x).abs() < 7.5 && (self.ms_y - g.y).abs() < 7.5 {
                if g.mode == GhostMode::Frightened {
                    eat_idx = Some(i);
                    break;
                } else {
                    killed = true;
                    break;
                }
            }
        }

        if let Some(gi) = eat_idx {
            self.ghosts[gi].mode = GhostMode::Eaten;
            let pts = 200 << self.ghost_combo.min(3);
            self.ghost_combo += 1;
            self.add_score(pts);
            self.audio.play_eat_ghost();
            self.popups.push(ScorePopup {
                x: self.ghosts[gi].x as i32 - 8,
                y: self.ghosts[gi].y as i32 + MAZE_Y_OFFSET - 4,
                text: pts.to_string(),
                timer: 40,
                color: MASTER_PALETTE[5],
            });
            self.state = GameState::EatPause;
            self.state_timer = 32;
        } else if killed {
            self.state = GameState::PlayerDying;
            self.state_timer = 75;
            self.audio.play_death();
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
                self.state_timer = 110;
            }
        } else {
            self.spawn_actors_for_active();
            self.state = GameState::Ready;
            self.state_timer = 85;
        }
    }

    fn record_high_score(&mut self) {
        let p = &self.players[self.active_player];
        self.high_scores.push(HighScoreEntry {
            initials: self.hs_initials,
            score: p.score,
            level: p.level,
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
        let idx = match ch {
            '0'..='9' => 0x30 + (ch as usize - '0' as usize),
            'A'..='Z' => 0x41 + (ch as usize - 'A' as usize),
            'a'..='z' => 0x41 + (ch as usize - 'a' as usize),
            '-' => {
                self.fill_rect(x + 1, y + 3, 6, 2, rgb);
                return;
            }
            '.' => {
                self.fill_rect(x + 3, y + 5, 2, 2, rgb);
                return;
            }
            '!' => {
                self.fill_rect(x + 3, y + 1, 2, 4, rgb);
                self.fill_rect(x + 3, y + 6, 2, 2, rgb);
                return;
            }
            '"' => {
                self.fill_rect(x + 1, y + 1, 2, 3, rgb);
                self.fill_rect(x + 5, y + 1, 2, 3, rgb);
                return;
            }
            '/' => 0x2f,
            _ => return,
        };
        let tile = &TILES_8X8[idx & 0xff];
        for r in 0..8 {
            for c in 0..8 {
                if tile[r * 8 + c] != 0 {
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

    fn draw_sprite(&mut self, dx: i32, dy: i32, sprite_idx: usize, pal_idx: usize, h_flip: bool, v_flip: bool) {
        let sp = &SPRITES_16[sprite_idx & 63];
        let pal = &PALETTES[pal_idx & 31];
        for sy in 0..16 {
            let fy = if v_flip { 15 - sy } else { sy };
            for sx in 0..16 {
                let fx = if h_flip { 15 - sx } else { sx };
                let c = sp[fy * 16 + fx];
                if c == 0 {
                    continue;
                }
                let ci = pal[c as usize] as usize;
                if ci == 0 {
                    continue;
                }
                self.put_px(dx + sx as i32, dy + sy as i32, MASTER_PALETTE[ci]);
            }
        }
    }

    fn render(&mut self) {
        self.framebuffer.fill(0);
        for i in (3..self.framebuffer.len()).step_by(4) {
            self.framebuffer[i] = 255;
        }

        self.render_top_hud();

        if self.state == GameState::Attract && self.attract_phase != 1 {
            self.render_attract();
            return;
        }

        self.render_maze();
        let hide_actors_for_intro = self.state == GameState::Ready && self.state_timer > 85;
        if !hide_actors_for_intro {
            self.render_fruit();
            self.render_ms_pacman();
            self.render_ghosts();
        }
        self.render_popups();
        if self.state == GameState::Attract {
            self.draw_text_centered(160, "DEMO PLAY", MASTER_PALETTE[9]);
            let mode = if self.free_play {
                "FREE PLAY".to_string()
            } else {
                format!("CREDIT {:02}", self.credits)
            };
            self.draw_text(16, 276, &mode, MASTER_PALETTE[15]);
        } else {
            self.render_bottom_hud();
        }

        match self.state {
            GameState::Ready => {
                if hide_actors_for_intro {
                    let tag = if self.active_player == 0 { "PLAYER ONE" } else { "PLAYER TWO" };
                    self.draw_text_centered(112, tag, MASTER_PALETTE[5]);
                }
                self.draw_text_centered(160, "READY!", MASTER_PALETTE[9]);
            }
            GameState::GameOver => {
                self.draw_text_centered(160, "GAME OVER", MASTER_PALETTE[1]);
            }
            GameState::HighScoreEntry => {
                self.render_high_score_entry();
            }
            _ => {}
        }
    }

    fn render_top_hud(&mut self) {
        let white = MASTER_PALETTE[15];
        self.draw_text(24, 0, "1UP", white);
        self.draw_text(72, 0, "HIGH SCORE", white);
        self.draw_text(176, 0, "2UP", white);

        let p1 = format!("{:>6}", self.players[0].score);
        let hi = format!("{:>6}", self.high_score);
        let p2 = if self.num_players == 2 {
            format!("{:>6}", self.players[1].score)
        } else {
            "      ".to_string()
        };
        self.draw_text(8, 8, &p1, white);
        self.draw_text(88, 8, &hi, white);
        self.draw_text(168, 8, &p2, white);
    }

    fn render_maze(&mut self) {
        let maze_idx = self.players[self.active_player].maze_idx % 4;
        let flash_white = self.state == GameState::LevelFlash && (self.frame_count / 10) % 2 == 0;
        let mp = &MAZE_PALETTES[maze_idx];
        let border_col = if flash_white { MASTER_PALETTE[15] } else { mp.border };
        let fill_col = if flash_white { MASTER_PALETTE[11] } else { mp.fill };
        let dot_col = mp.dot;

        for r in 0..MAZE_ROWS {
            for c in 0..COLS {
                let t = self.players[self.active_player].grid[r * COLS + c];
                let x = (c as i32) * 8;
                let y = MAZE_Y_OFFSET + (r as i32) * 8;
                match t {
                    Tile::Wall => {
                        let (up, dn, lf, rt, up_lf, up_rt, dn_lf, dn_rt) = {
                            let grid = &self.players[self.active_player].grid;
                            let is_wall = |rr: isize, cc: isize| -> bool {
                                if rr < 0 || rr >= MAZE_ROWS as isize || cc < 0 || cc >= COLS as isize {
                                    false
                                } else {
                                    grid[rr as usize * COLS + cc as usize] == Tile::Wall
                                }
                            };
                            let ri = r as isize;
                            let ci = c as isize;
                            (
                                is_wall(ri - 1, ci),
                                is_wall(ri + 1, ci),
                                is_wall(ri, ci - 1),
                                is_wall(ri, ci + 1),
                                is_wall(ri - 1, ci - 1),
                                is_wall(ri - 1, ci + 1),
                                is_wall(ri + 1, ci - 1),
                                is_wall(ri + 1, ci + 1),
                            )
                        };

                        // Seamless Ms. Pac-Man solid tinted wall interior + continuous crisp outline
                        let x0 = if lf { x } else { x + 1 };
                        let x1 = if rt { x + 8 } else { x + 7 };
                        let y0 = if up { y } else { y + 1 };
                        let y1 = if dn { y + 8 } else { y + 7 };
                        self.fill_rect(x0, y0, x1 - x0, y1 - y0, fill_col);
                        if !up { self.fill_rect(x0, y0, x1 - x0, 1, border_col); }
                        if !dn { self.fill_rect(x0, y1 - 1, x1 - x0, 1, border_col); }
                        if !lf { self.fill_rect(x0, y0, 1, y1 - y0, border_col); }
                        if !rt { self.fill_rect(x1 - 1, y0, 1, y1 - y0, border_col); }
                        // Concave inner corner pixels so inner block turns connect cleanly
                        if up && lf && !up_lf { self.put_px(x, y, border_col); }
                        if up && rt && !up_rt { self.put_px(x + 7, y, border_col); }
                        if dn && lf && !dn_lf { self.put_px(x, y + 7, border_col); }
                        if dn && rt && !dn_rt { self.put_px(x + 7, y + 7, border_col); }
                    }
                    Tile::Gate => {
                        self.fill_rect(x, y + 3, 8, 2, MASTER_PALETTE[3]);
                    }
                    Tile::Dot => {
                        self.fill_rect(x + 3, y + 3, 2, 2, dot_col);
                    }
                    Tile::Energizer => {
                        if (self.frame_count / 10) % 2 == 0 {
                            self.fill_rect(x + 2, y + 1, 4, 6, dot_col);
                            self.fill_rect(x + 1, y + 2, 6, 4, dot_col);
                        }
                    }
                    Tile::Empty => {}
                }
            }
        }
    }

    fn render_fruit(&mut self) {
        if !self.fruit.active {
            return;
        }
        let bounce_y = if (self.fruit.bounce_phase / 6) % 2 == 0 { -2 } else { 1 };
        self.draw_sprite(
            self.fruit.x.round() as i32 - 8,
            MAZE_Y_OFFSET + self.fruit.y.round() as i32 - 8 + bounce_y,
            self.fruit.sprite_idx,
            self.fruit.pal_idx,
            false,
            false,
        );
    }

    fn render_ms_pacman(&mut self) {
        let px = self.ms_x.round() as i32 - 8;
        let py = MAZE_Y_OFFSET + self.ms_y.round() as i32 - 8;

        if self.state == GameState::PlayerDying {
            // Iconic Ms. Pac-Man spinning death animation
            let spin = [53, 54, 55, 52][((self.frame_count / 4) % 4) as usize];
            self.draw_sprite(px, py, spin, 9, false, false);
            return;
        }

        let phase = (self.ms_anim / 3) % 4;
        let sp = if phase == 0 {
            49 // Closed with bow
        } else {
            match self.ms_dir {
                Dir::Left => 53,
                Dir::Right => 55,
                Dir::Up => 54,
                Dir::Down => 52,
            }
        };
        let h_flip = phase == 0 && self.ms_dir == Dir::Right;
        self.draw_sprite(px, py, sp, 9, h_flip, false);
    }

    fn render_ghosts(&mut self) {
        let ghosts = self.ghosts.clone();
        let wiggle = ((self.frame_count / 6) % 2) as usize;
        for g in &ghosts {
            let gx = g.x.round() as i32 - 8;
            let gy = MAZE_Y_OFFSET + g.y.round() as i32 - 8;
            let dir_base = match g.dir {
                Dir::Right => 32,
                Dir::Down => 34,
                Dir::Left => 36,
                Dir::Up => 38,
            };
            match g.mode {
                GhostMode::Frightened => {
                    let flash = self.fright_timer < 120 && (self.fright_timer / 8) % 2 == 0;
                    let pal = if flash { 17 } else { 16 };
                    self.draw_sprite(gx, gy, 28 + wiggle, pal, false, false);
                }
                GhostMode::Eaten => {
                    self.draw_sprite(gx, gy, dir_base, 25, false, false);
                }
                _ => {
                    let pal = match g.id {
                        0 => 1, // Blinky Red
                        1 => 3, // Pinky Pink
                        2 => 5, // Inky Cyan
                        _ => 7, // Sue Orange
                    };
                    self.draw_sprite(gx, gy, dir_base + wiggle, pal, false, false);
                }
            }
        }
    }

    fn render_popups(&mut self) {
        let pops = self.popups.clone();
        for pop in &pops {
            self.draw_text(pop.x, pop.y, &pop.text, pop.color);
        }
    }

    fn render_bottom_hud(&mut self) {
        let lives = (self.active().lives - 1).clamp(0, 5);
        for i in 0..lives {
            self.draw_sprite(8 + i * 16, 272, 53, 9, false, false);
        }

        let mode = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CR {:02}", self.credits)
        };
        self.draw_text(80, 276, &mode, MASTER_PALETTE[5]);

        // Recent fruit progression icons on bottom right
        let lv = self.active().level;
        let show = lv.min(4) as usize;
        for i in 0..show {
            let (sp, pal, _) = fruit_for_level(lv - i as u32, i as u64);
            self.draw_sprite(206 - (i as i32) * 16, 272, sp, pal, false, false);
        }
    }

    fn render_attract(&mut self) {
        let yellow = MASTER_PALETTE[9];
        let red = MASTER_PALETTE[1];
        let pink = MASTER_PALETTE[3];
        let cyan = MASTER_PALETTE[5];
        let orange = MASTER_PALETTE[7];
        let white = MASTER_PALETTE[15];

        if self.attract_phase == 2 {
            // High Scores & Bonus Fruit legend
            self.draw_text_centered(32, "\"MS PAC-MAN\"", orange);
            self.draw_text_centered(52, "HIGH SCORES", cyan);
            let top5: Vec<(String, u32, u32)> = self
                .high_scores
                .iter()
                .take(5)
                .map(|e| (e.initials.iter().collect(), e.score, e.level))
                .collect();
            for (i, (init, sc, lv)) in top5.iter().enumerate() {
                let line = format!("{}. {}  {:>5} L{}", i + 1, init, sc, lv);
                self.draw_text(32, 70 + (i as i32) * 14, &line, if i == 0 { yellow } else { white });
            }

            self.draw_text_centered(150, "BONUS FRUIT", pink);
            let fruits: [(usize, usize, &str, i32, i32); 7] = [
                (0, 20, "100", 24, 168),
                (1, 18, "200", 120, 168),
                (2, 21, "500", 24, 188),
                (3, 20, "700", 120, 188),
                (4, 18, "1000", 24, 208),
                (5, 23, "2000", 120, 208),
                (6, 22, "5000", 72, 228),
            ];
            for &(sp, pal, pts, fx, fy) in &fruits {
                self.draw_sprite(fx, fy - 4, sp, pal, false, false);
                self.draw_text(fx + 22, fy, pts, white);
            }

            let blink = (self.frame_count / 24) % 2 == 0;
            let prompt = if self.free_play || self.credits > 0 {
                "PRESS 1P OR 2P START"
            } else {
                "INSERT COIN"
            };
            if blink {
                self.draw_text_centered(256, prompt, yellow);
            }
            let mode = if self.free_play {
                "FREE PLAY".to_string()
            } else {
                format!("CREDIT {:02}", self.credits)
            };
            self.draw_text(16, 276, &mode, white);
            return;
        }

        // Phase 0: Authentic MAME Ms. Pac-Man Marquee & Cast March-In Parade!
        self.draw_text_centered(54, "\"MS PAC-MAN\"", orange);

        // Chasing-dot red/white marquee box matching MAME (x=60..196, y=88..152)
        let bx = 60;
        let by = 88;
        let bw = 136;
        let bh = 64;
        let mut perim: Vec<(i32, i32)> = Vec::new();
        for x in (bx..=bx + bw).step_by(4) {
            perim.push((x, by));
        }
        for y in (by + 4..=by + bh).step_by(4) {
            perim.push((bx + bw, y));
        }
        for x in (bx..bx + bw).step_by(4).rev() {
            perim.push((x, by + bh));
        }
        for y in (by + 4..by + bh).step_by(4).rev() {
            perim.push((bx, y));
        }
        let chase = (self.frame_count / 2) as usize;
        for (i, &(px, py)) in perim.iter().enumerate() {
            let is_white = ((i + chase) % 16) == 0;
            self.fill_rect(px, py, 2, 2, if is_white { white } else { red });
        }

        // Sequential cast march-in: Blinky (0), Pinky (95), Inky (190), Sue (285), Ms. Pac-Man (380)
        let t = self.attract_timer as i32;
        let wiggle = ((self.frame_count / 5) % 2) as usize;

        if t < 380 {
            self.draw_text(80, 104, "WITH", white);
            let (name, col) = if t < 95 {
                ("BLINKY", red)
            } else if t < 190 {
                ("PINKY", pink)
            } else if t < 285 {
                ("INKY", cyan)
            } else {
                ("SUE", orange)
            };
            self.draw_text(104, 128, name, col);
        } else {
            self.draw_text(80, 104, "STARRING", white);
            self.draw_text(80, 128, "MS PAC-MAN", yellow);
        }

        // Ghosts march from right edge (x=220, y=160) -> left to x=40 -> up to parked y (84, 100, 116, 132)
        let ghost_pals = [1usize, 3, 5, 7];
        for (i, &pal) in ghost_pals.iter().enumerate() {
            let start_t = (i as i32) * 95;
            if t < start_t {
                continue;
            }
            let gt = t - start_t;
            let walk_left_frames = 60; // 220 -> 40 at 3px/frame
            let target_y = 84 + (i as i32) * 16;
            let (gx, gy, dir_base) = if gt < walk_left_frames {
                (220 - gt * 3, 160, 36usize) // Walking Left
            } else {
                let up_t = gt - walk_left_frames;
                let y = (160 - up_t * 3).max(target_y);
                let spr_dir = if y > target_y { 38usize } else { 32usize }; // Up while climbing, Right when parked
                (40, y, spr_dir)
            };
            let anim = if gy == target_y && gx == 40 { 0 } else { wiggle };
            self.draw_sprite(gx, gy, dir_base + anim, pal, false, false);
        }

        // Ms. Pac-Man marches in from right (x=220, y=160) to center-bottom of marquee (x=140, y=160)
        if t >= 380 {
            let mt = t - 380;
            let mx = (220 - mt * 2).max(140);
            let chomp = if ((self.frame_count / 4) % 2) == 0 { 53 } else { 49 };
            self.draw_sprite(mx, 160, chomp, 9, false, false);
        }

        let blink = (self.frame_count / 24) % 2 == 0;
        let prompt = if self.free_play || self.credits > 0 {
            "PRESS 1P OR 2P START"
        } else {
            "INSERT COIN"
        };
        if blink {
            self.draw_text_centered(216, prompt, pink);
        }
        self.draw_text_centered(238, "BONUS MS PAC-MAN AT 10000", cyan);

        let mode = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CREDIT {:02}", self.credits)
        };
        self.draw_text(16, 276, &mode, white);
    }

    fn render_high_score_entry(&mut self) {
        self.fill_rect(20, 100, 184, 86, [0, 0, 0]);
        self.draw_text_centered(108, "NEW HIGH SCORE!", MASTER_PALETTE[9]);
        self.draw_text_centered(122, "ENTER INITIALS", MASTER_PALETTE[3]);
        for i in 0..3 {
            let x = 88 + (i as i32) * 20;
            let col = if i == self.hs_cursor { MASTER_PALETTE[1] } else { MASTER_PALETTE[15] };
            self.draw_char(x, 144, self.hs_initials[i], col);
            if i == self.hs_cursor && (self.frame_count / 10) % 2 == 0 {
                self.fill_rect(x, 154, 8, 2, MASTER_PALETTE[9]);
            }
        }
        self.draw_text_centered(166, "ACTION TO CONFIRM", MASTER_PALETTE[15]);
    }
}

impl Default for MsPacManGame {
    fn default() -> Self {
        Self::new(true)
    }
}
