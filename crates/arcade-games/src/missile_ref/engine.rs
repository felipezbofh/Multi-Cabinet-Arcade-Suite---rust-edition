use super::audio::{MissileAudio, SAMPLES_PER_FRAME};

#[path = "render.rs"]
mod render;

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 231;
pub const GROUND_Y: f32 = 212.0;
pub const BASE_XS: [f32; 3] = [20.0, 123.0, 240.0];
pub const BASE_TOP_Y: f32 = 206.0;
/// Where interceptors leave a base.
pub const LAUNCH_Y: f32 = 206.0;
pub const CITY_XS: [f32; 6] = [44.0, 71.0, 95.0, 148.0, 180.0, 208.0];

// Speeds are in pixels per 1/60 s frame, measured on the arcade.
pub const SIDE_SPEED: f32 = 2.5;
pub const CENTER_SPEED: f32 = 7.1;
pub const AIRCRAFT_SPEED: f32 = 0.5;
/// Full size of a blast. Its radius runs a little past this, which holds it open.
pub const BLAST_RADIUS: f32 = 13.0;
const BLAST_PEAK: f32 = 14.4;
const BLAST_RATE: f32 = 0.22;
/// Frames of the "PLAYER 1 / 1 X POINTS" card.
pub const INTRO_FRAMES: u16 = 150;
pub const THE_END_FRAMES: u16 = 500;
pub const LOGO_FRAMES: u32 = 320;
pub const DEMO_END: u32 = 3200;
pub const ATTRACT_FRAMES: u32 = 4200;

/// How fast incoming missiles fall in each wave.
pub fn fall_speed(wave: u32) -> f32 {
    const SPEEDS: [f32; 9] = [0.173, 0.254, 0.365, 0.5, 0.66, 0.85, 1.1, 1.25, 1.4];
    SPEEDS[(wave.clamp(1, 9) - 1) as usize]
}

/// The radius a blast is drawn at, and catches things within.
pub fn blast_radius(ex: &Explosion) -> f32 {
    ex.radius.min(BLAST_RADIUS)
}

/// Grows, holds and shrinks one blast.
fn step_blast(ex: &mut Explosion) {
    if ex.expanding {
        ex.radius += BLAST_RATE;
        ex.expanding = ex.radius < ex.max_radius;
    } else {
        ex.radius -= BLAST_RATE;
        ex.active = ex.radius > 2.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Attract,
    WaveIntro,
    Playing,
    WaveTally,
    TheEnd,
    HighScoreEntry,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameInputs {
    pub aim_dx: f32,
    pub aim_dy: f32,
    pub abs_cursor: Option<(f32, f32)>,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub fire_left: bool,
    pub fire_mid: bool,
    pub fire_right: bool,
    pub fire_auto: bool,
    pub p2_aim_dx: f32,
    pub p2_aim_dy: f32,
    pub p2_fire_left: bool,
    pub p2_fire_mid: bool,
    pub p2_fire_right: bool,
    pub p2_fire_auto: bool,
    pub coin1: bool,
    pub coin2: bool,
    pub start1: bool,
    pub start2: bool,
}

#[derive(Clone, Debug)]
pub struct Base {
    pub x: f32,
    pub y: f32,
    pub ammo: u8,
    pub alive: bool,
}

#[derive(Clone, Debug)]
pub struct FriendlyMissile {
    pub start_x: f32,
    pub start_y: f32,
    pub x: f32,
    pub y: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub speed: f32,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Icbm,
    SmartBomb,
}

#[derive(Clone, Debug)]
pub struct EnemyMissile {
    pub start_x: f32,
    pub start_y: f32,
    pub x: f32,
    pub y: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub vx: f32,
    pub vy: f32,
    pub speed: f32,
    pub kind: EnemyKind,
    pub can_split: bool,
    pub split_y: f32,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AircraftKind {
    Bomber,
    Satellite,
}

#[derive(Clone, Debug)]
pub struct Aircraft {
    pub kind: AircraftKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub drop_cd: u16,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct Explosion {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub max_radius: f32,
    pub expanding: bool,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub score: u32,
    pub wave: u32,
}

#[derive(Clone, Debug)]
pub struct PlayerProgress {
    pub score: u32,
    pub wave: u32,
    pub cities: [bool; 6],
    pub bonus_cities_banked: u32,
    pub next_bonus_score: u32,
    pub bases: [Base; 3],
    pub wave_icbms_left: u16,
    pub wave_aircraft_left: u8,
    pub spawn_cd: u16,
    pub aircraft_cd: u16,
}

fn new_bases() -> [Base; 3] {
    [
        Base { x: BASE_XS[0], y: BASE_TOP_Y, ammo: 10, alive: true },
        Base { x: BASE_XS[1], y: BASE_TOP_Y, ammo: 10, alive: true },
        Base { x: BASE_XS[2], y: BASE_TOP_Y, ammo: 10, alive: true },
    ]
}

fn wave_icbm_count(wave: u32) -> u16 {
    const COUNTS: [u16; 19] = [12, 15, 18, 12, 16, 14, 17, 10, 13, 16, 19, 12, 14, 16, 18, 14, 17, 19, 22];
    COUNTS[(wave.clamp(1, 19) - 1) as usize]
}

fn wave_multiplier(wave: u32) -> u32 {
    ((wave + 1) / 2).clamp(1, 6)
}

fn new_player_progress() -> PlayerProgress {
    PlayerProgress {
        score: 0,
        wave: 1,
        cities: [true; 6],
        bonus_cities_banked: 0,
        next_bonus_score: 10_000,
        bases: new_bases(),
        wave_icbms_left: wave_icbm_count(1),
        wave_aircraft_left: 0,
        spawn_cd: 0,
        aircraft_cd: 180,
    }
}

pub struct MissileGame {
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
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub friendly_missiles: Vec<FriendlyMissile>,
    pub enemy_missiles: Vec<EnemyMissile>,
    pub aircraft: Vec<Aircraft>,
    pub explosions: Vec<Explosion>,

    pub tally_missiles_done: u32,
    pub tally_cities_done: u32,
    pub tally_timer: u16,

    pub state_timer: u16,
    pub frame_count: u64,
    pub rng_state: u64,
    pub attract_timer: u32,
    pub attract_ai_cd: u16,
    pub attract_logo_blasts: Vec<Explosion>,
    /// Bites the blasts have taken out of the title.
    pub logo_holes: Vec<(f32, f32)>,
    /// How many times the attract sequence has gone round.
    pub attract_round: u32,

    pub prev_fire_l: bool,
    pub prev_fire_m: bool,
    pub prev_fire_r: bool,
    pub prev_fire_auto: bool,
    pub prev_coin1: bool,
    pub prev_coin2: bool,
    pub prev_start1: bool,
    pub prev_start2: bool,
    pub prev_hs_up: bool,
    pub prev_hs_down: bool,
    pub prev_hs_left: bool,
    pub prev_hs_right: bool,

    pub audio: MissileAudio,
    pub last_audio_samples: Vec<f32>,
    pub framebuffer: [u8; WIDTH * HEIGHT * 4],
}

impl MissileGame {
    pub fn new(free_play: bool) -> Self {
        let high_scores = vec![
            HighScoreEntry { initials: ['D', 'F', 'N'], score: 7500, wave: 3 },
            HighScoreEntry { initials: ['C', 'M', 'D'], score: 7495, wave: 3 },
            HighScoreEntry { initials: ['S', 'I', 'L'], score: 7330, wave: 3 },
            HighScoreEntry { initials: ['A', 'T', 'R'], score: 7250, wave: 3 },
            HighScoreEntry { initials: ['I', 'C', 'B'], score: 7200, wave: 3 },
            HighScoreEntry { initials: ['R', 'D', 'R'], score: 7150, wave: 3 },
            HighScoreEntry { initials: ['B', 'A', 'S'], score: 7005, wave: 3 },
            HighScoreEntry { initials: ['S', 'K', 'Y'], score: 6950, wave: 3 },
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
            cursor_x: (WIDTH as f32) * 0.5,
            cursor_y: 110.0,
            friendly_missiles: Vec::new(),
            enemy_missiles: Vec::new(),
            aircraft: Vec::new(),
            explosions: Vec::new(),
            tally_missiles_done: 0,
            tally_cities_done: 0,
            tally_timer: 0,
            state_timer: 0,
            frame_count: 0,
            rng_state: 0x1980_A7A1_5110,
            attract_timer: 0,
            attract_ai_cd: 18,
            attract_round: 0,
            attract_logo_blasts: Vec::new(),
            logo_holes: Vec::new(),
            prev_fire_l: false,
            prev_fire_m: false,
            prev_fire_r: false,
            prev_fire_auto: false,
            prev_coin1: false,
            prev_coin2: false,
            prev_start1: false,
            prev_start2: false,
            prev_hs_up: false,
            prev_hs_down: false,
            prev_hs_left: false,
            prev_hs_right: false,
            audio: MissileAudio::new(),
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
        let mut earned_city = false;
        {
            let p = &mut self.players[self.active_player];
            p.score = p.score.saturating_add(pts);
            while p.score >= p.next_bonus_score {
                p.next_bonus_score = p.next_bonus_score.saturating_add(10_000);
                p.bonus_cities_banked += 1;
                earned_city = true;
            }
            if p.score > self.high_score {
                self.high_score = p.score;
            }
        }
        if earned_city {
            self.audio.play_bonus_city();
        }
    }

    fn start_game(&mut self, count: usize) {
        self.num_players = count.clamp(1, 2);
        self.active_player = 0;
        self.players = [new_player_progress(), new_player_progress()];
        self.cursor_x = 127.0;
        self.cursor_y = 151.0;
        self.prepare_wave();
    }

    fn prepare_wave(&mut self) {
        let p = &mut self.players[self.active_player];
        // Rebuild any ruined cities if banked bonus cities exist
        for i in 0..6 {
            if !p.cities[i] && p.bonus_cities_banked > 0 {
                p.cities[i] = true;
                p.bonus_cities_banked -= 1;
            }
        }
        p.bases = new_bases();
        p.wave_icbms_left = wave_icbm_count(p.wave);
        p.wave_aircraft_left = if p.wave >= 2 { ((p.wave / 2) as u8).min(3) } else { 0 };
        p.spawn_cd = 0;
        p.aircraft_cd = 160;
        self.friendly_missiles.clear();
        self.enemy_missiles.clear();
        self.aircraft.clear();
        self.explosions.clear();
        self.state = GameState::WaveIntro;
        self.state_timer = INTRO_FRAMES;
        self.audio.play_wave_start();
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

        let (dx, dy, fl, fm, fr, fa) = if self.active_player == 1 {
            (
                inputs.p2_aim_dx,
                inputs.p2_aim_dy,
                inputs.p2_fire_left,
                inputs.p2_fire_mid,
                inputs.p2_fire_right,
                inputs.p2_fire_auto,
            )
        } else {
            (
                inputs.aim_dx,
                inputs.aim_dy,
                inputs.fire_left,
                inputs.fire_mid,
                inputs.fire_right,
                inputs.fire_auto,
            )
        };
        let fl_edge = fl && !self.prev_fire_l;
        let fm_edge = fm && !self.prev_fire_m;
        let fr_edge = fr && !self.prev_fire_r;
        let fa_edge = fa && !self.prev_fire_auto;
        self.prev_fire_l = fl;
        self.prev_fire_m = fm;
        self.prev_fire_r = fr;
        self.prev_fire_auto = fa;

        match self.state {
            GameState::Attract => {
                self.update_attract();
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
            GameState::WaveIntro => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Playing;
                }
            }
            GameState::Playing => {
                self.update_playing(&inputs, dx, dy, fl_edge, fm_edge, fr_edge, fa_edge);
            }
            GameState::WaveTally => {
                self.update_tally();
            }
            GameState::TheEnd => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    let score = self.players[self.active_player].score;
                    let qualifies = score > 0
                        && (self.high_scores.len() < 8
                            || score > self.high_scores.last().map(|e| e.score).unwrap_or(0));
                    if qualifies {
                        self.hs_initials = ['A', 'A', 'A'];
                        self.hs_cursor = 0;
                        self.state = GameState::HighScoreEntry;
                    } else {
                        self.state = GameState::Attract;
                    }
                }
            }
            GameState::HighScoreEntry => {
                if inputs.up && !self.prev_hs_up {
                    let ch = self.hs_initials[self.hs_cursor];
                    self.hs_initials[self.hs_cursor] = if ch == 'Z' { 'A' } else { ((ch as u8) + 1) as char };
                }
                if inputs.down && !self.prev_hs_down {
                    let ch = self.hs_initials[self.hs_cursor];
                    self.hs_initials[self.hs_cursor] = if ch == 'A' { 'Z' } else { ((ch as u8) - 1) as char };
                }
                if inputs.left && !self.prev_hs_left && self.hs_cursor > 0 {
                    self.hs_cursor -= 1;
                }
                if (inputs.right && !self.prev_hs_right) || fa_edge || fm_edge || fl_edge || fr_edge {
                    if self.hs_cursor < 2 {
                        self.hs_cursor += 1;
                    } else {
                        self.record_high_score();
                        self.state = GameState::Attract;
                    }
                }
                self.prev_hs_up = inputs.up;
                self.prev_hs_down = inputs.down;
                self.prev_hs_left = inputs.left;
                self.prev_hs_right = inputs.right;
            }
        }

        let aircraft_active = self.state == GameState::Playing && self.aircraft.iter().any(|a| a.active);
        let smart_active = self.state == GameState::Playing
            && self.enemy_missiles.iter().any(|m| m.active && m.kind == EnemyKind::SmartBomb);
        self.audio.set_smart_bomb_hum(smart_active);
        self.audio.satellite = self.aircraft.iter().any(|a| a.kind == AircraftKind::Satellite);
        self.last_audio_samples = self.audio.step_frame(aircraft_active);
        self.render();
    }

    pub fn fire_from_base(&mut self, base_idx: usize) -> bool {
        let p = &mut self.players[self.active_player];
        if !p.bases[base_idx].alive || p.bases[base_idx].ammo == 0 {
            self.audio.play_empty();
            return false;
        }
        p.bases[base_idx].ammo -= 1;
        let low = p.bases[base_idx].ammo == 3;
        let sx = p.bases[base_idx].x;
        let sy = LAUNCH_Y;
        let speed = if base_idx == 1 { CENTER_SPEED } else { SIDE_SPEED };
        self.friendly_missiles.push(FriendlyMissile {
            start_x: sx,
            start_y: sy,
            x: sx,
            y: sy,
            target_x: self.cursor_x,
            target_y: self.cursor_y,
            speed,
            active: true,
        });
        self.audio.play_launch();
        if low {
            self.audio.play_low_ammo();
        }
        true
    }

    fn fire_nearest_base(&mut self) -> bool {
        let cx = self.cursor_x;
        let mut order: Vec<(usize, f32)> = self.players[self.active_player]
            .bases
            .iter()
            .enumerate()
            .filter(|(_, b)| b.alive && b.ammo > 0)
            .map(|(i, b)| (i, (b.x - cx).abs()))
            .collect();
        order.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        if let Some((best, _)) = order.first() {
            return self.fire_from_base(*best);
        }
        false
    }

    fn update_playing(
        &mut self,
        inputs: &GameInputs,
        dx: f32,
        dy: f32,
        fl_edge: bool,
        fm_edge: bool,
        fr_edge: bool,
        fa_edge: bool,
    ) {
        // 1. Update cursor (mouse/trackpad OR stick/keyboard)
        if let Some((mx, my)) = inputs.abs_cursor {
            self.cursor_x = mx.clamp(8.0, (WIDTH as f32) - 8.0);
            self.cursor_y = my.clamp(20.0, BASE_TOP_Y - 12.0);
        } else {
            let aim_spd = 3.2_f32;
            self.cursor_x = (self.cursor_x + dx * aim_spd).clamp(8.0, (WIDTH as f32) - 8.0);
            self.cursor_y = (self.cursor_y + dy * aim_spd).clamp(20.0, BASE_TOP_Y - 12.0);
        }

        // 2. Fire controls
        if fl_edge {
            self.fire_from_base(0);
        }
        if fm_edge {
            self.fire_from_base(1);
        }
        if fr_edge {
            self.fire_from_base(2);
        }
        if fa_edge {
            self.fire_nearest_base();
        }

        // 3. Move friendly interceptors & trigger bursts at target
        for m in &mut self.friendly_missiles {
            if !m.active {
                continue;
            }
            let ddx = m.target_x - m.x;
            let ddy = m.target_y - m.y;
            let dist = (ddx * ddx + ddy * ddy).sqrt();
            if dist <= m.speed {
                m.x = m.target_x;
                m.y = m.target_y;
                m.active = false;
                self.explosions.push(Explosion {
                    x: m.target_x,
                    y: m.target_y,
                    radius: 2.0,
                    max_radius: BLAST_PEAK,
                    expanding: true,
                    active: true,
                });
                self.audio.play_explosion();
            } else {
                m.x += (ddx / dist) * m.speed;
                m.y += (ddy / dist) * m.speed;
            }
        }
        self.friendly_missiles.retain(|m| m.active);

        // 4. Spawn enemy ICBMs & Aircraft
        self.spawn_wave_threats();

        // 5. Move Aircraft & drop mid-air ICBMs
        let mut ac_drops = Vec::new();
        let wave = self.players[self.active_player].wave;
        for ac in &mut self.aircraft {
            if !ac.active {
                continue;
            }
            ac.x += ac.vx;
            if ac.x < -20.0 || ac.x > WIDTH as f32 + 20.0 {
                ac.active = false;
                continue;
            }
            if ac.drop_cd > 0 {
                ac.drop_cd -= 1;
            } else if ac.x > 24.0 && ac.x < WIDTH as f32 - 24.0 {
                ac.drop_cd = 95;
                ac_drops.push((ac.x, ac.y + 4.0));
            }
        }
        for (ax, ay) in ac_drops {
            self.spawn_enemy_missile_from(ax, ay, false);
        }

        // 6. Move enemy missiles (including MIRV splits & Smart Bomb explosion dodging)
        let mult = wave_multiplier(wave);
        let mut splits: Vec<(f32, f32)> = Vec::new();
        let mut base_or_city_hit = false;

        let elen = self.enemy_missiles.len();
        for idx in 0..elen {
            let mut em = self.enemy_missiles[idx].clone();
            if !em.active {
                continue;
            }

            // Smart bomb dodges away from nearby explosions!
            if em.kind == EnemyKind::SmartBomb {
                for ex in &self.explosions {
                    if !ex.active {
                        continue;
                    }
                    let ddx = em.x - ex.x;
                    let ddy = em.y - ex.y;
                    let dist = (ddx * ddx + ddy * ddy).sqrt();
                    if dist < ex.radius + 14.0 && dist > 0.1 {
                        em.x += (ddx / dist) * 1.4;
                        em.y -= 0.6;
                    }
                }
            }

            em.x += em.vx;
            em.y += em.vy;

            if em.can_split && em.y >= em.split_y {
                em.can_split = false;
                splits.push((em.x, em.y));
            }

            if em.y >= BASE_TOP_Y {
                em.active = false;
                // Check city & base damage
                let p = &mut self.players[self.active_player];
                for ci in 0..6 {
                    if p.cities[ci] && (em.x - CITY_XS[ci]).abs() <= 11.0 {
                        p.cities[ci] = false;
                        base_or_city_hit = true;
                    }
                }
                for bi in 0..3 {
                    if p.bases[bi].alive && (em.x - BASE_XS[bi]).abs() <= 11.0 {
                        p.bases[bi].alive = false;
                        p.bases[bi].ammo = 0;
                        base_or_city_hit = true;
                    }
                }
                self.explosions.push(Explosion {
                    x: em.x,
                    y: BASE_TOP_Y,
                    radius: 3.0,
                    max_radius: BLAST_PEAK,
                    expanding: true,
                    active: true,
                });
            }

            self.enemy_missiles[idx] = em;
        }
        for (sx, sy) in splits {
            self.spawn_enemy_missile_from(sx, sy, false);
        }

        if base_or_city_hit {
            self.audio.play_city_hit();
        }

        // 7. Update Explosions & Destroy Caught Threats
        let mut points_gained = 0_u32;
        for ex in &mut self.explosions {
            if !ex.active {
                continue;
            }
            step_blast(ex);
            let radius = blast_radius(ex);

            for em in &mut self.enemy_missiles {
                if !em.active {
                    continue;
                }
                let dx2 = em.x - ex.x;
                let dy2 = em.y - ex.y;
                if dx2 * dx2 + dy2 * dy2 <= radius * radius {
                    em.active = false;
                    let base_pts = if em.kind == EnemyKind::SmartBomb { 125 } else { 25 };
                    points_gained += base_pts * mult;
                }
            }
            for ac in &mut self.aircraft {
                if !ac.active {
                    continue;
                }
                let dx2 = ac.x - ex.x;
                let dy2 = ac.y - ex.y;
                if dx2 * dx2 + dy2 * dy2 <= (radius + 5.0) * (radius + 5.0) {
                    ac.active = false;
                    points_gained += 100 * mult;
                }
            }
        }
        if points_gained > 0 {
            self.add_score(points_gained);
        }

        self.enemy_missiles.retain(|m| m.active);
        self.aircraft.retain(|a| a.active);
        self.explosions.retain(|e| e.active);

        // 8. Check Wave End
        let p = &self.players[self.active_player];
        let done = p.wave_icbms_left == 0
            && p.wave_aircraft_left == 0
            && self.enemy_missiles.is_empty()
            && self.aircraft.is_empty()
            && self.explosions.is_empty()
            && self.friendly_missiles.is_empty();

        if done {
            self.tally_missiles_done = 0;
            self.tally_cities_done = 0;
            self.tally_timer = 15;
            self.state = GameState::WaveTally;
        }
    }

    fn spawn_wave_threats(&mut self) {
        let wave = self.players[self.active_player].wave;
        if self.players[self.active_player].wave_icbms_left > 0 {
            if self.players[self.active_player].spawn_cd > 0 {
                self.players[self.active_player].spawn_cd -= 1;
            } else {
                // Four at a time, and never more than eight falling.
                let room = 8_usize.saturating_sub(self.enemy_missiles.len()) as u16;
                let batch = room.min(4).min(self.players[self.active_player].wave_icbms_left);
                for _ in 0..batch {
                    let sx = 14.0 + (self.next_rand() % (WIDTH as u64 - 28)) as f32;
                    let can_split = (self.next_rand() % 5) == 0 && wave >= 2;
                    self.spawn_enemy_missile_from(sx, 12.0, can_split);
                }
                self.players[self.active_player].wave_icbms_left -= batch;
                // The next group waits until this one has fallen a fair way.
                self.players[self.active_player].spawn_cd = (45.0 / fall_speed(wave)) as u16;
            }
        }

        if self.players[self.active_player].wave_aircraft_left > 0 {
            if self.players[self.active_player].aircraft_cd > 0 {
                self.players[self.active_player].aircraft_cd -= 1;
            } else {
                self.players[self.active_player].wave_aircraft_left -= 1;
                self.players[self.active_player].aircraft_cd = 210;
                let from_left = (self.next_rand() % 2) == 0;
                let kind = if (self.next_rand() % 2) == 0 {
                    AircraftKind::Bomber
                } else {
                    AircraftKind::Satellite
                };
                let y = 42.0 + (self.next_rand() % 48) as f32;
                let vx = if from_left { AIRCRAFT_SPEED } else { -AIRCRAFT_SPEED };
                let x = if from_left { -12.0 } else { WIDTH as f32 + 12.0 };
                self.aircraft.push(Aircraft {
                    kind,
                    x,
                    y,
                    vx,
                    drop_cd: 75,
                    active: true,
                });
            }
        }
    }

    fn spawn_enemy_missile_from(&mut self, sx: f32, sy: f32, can_split: bool) {
        let wave = self.players[self.active_player].wave;
        let mut targets: Vec<f32> = Vec::new();
        {
            let p = &self.players[self.active_player];
            for (i, &alive) in p.cities.iter().enumerate() {
                if alive {
                    targets.push(CITY_XS[i]);
                }
            }
            for (i, b) in p.bases.iter().enumerate() {
                if b.alive {
                    targets.push(BASE_XS[i]);
                }
            }
        }
        if targets.is_empty() {
            targets.extend_from_slice(&CITY_XS);
        }
        let r = self.next_rand();
        let tx = targets[(r as usize) % targets.len()];
        let ty = BASE_TOP_Y;
        let dx = tx - sx;
        let dy = ty - sy;
        let dist = (dx * dx + dy * dy).sqrt().max(1.0);
        // Falling speed is fixed for the wave; slanted missiles cover more ground.
        let speed = fall_speed(wave) * dist / dy.max(1.0);
        let is_smart = wave >= 4 && (r % 6) == 0;
        self.enemy_missiles.push(EnemyMissile {
            start_x: sx,
            start_y: sy,
            x: sx,
            y: sy,
            target_x: tx,
            target_y: ty,
            vx: (dx / dist) * speed,
            vy: (dy / dist) * speed,
            speed,
            kind: if is_smart { EnemyKind::SmartBomb } else { EnemyKind::Icbm },
            can_split,
            split_y: 65.0 + (r % 55) as f32,
            active: true,
        });
    }

    fn update_tally(&mut self) {
        if self.tally_timer > 0 {
            self.tally_timer -= 1;
            return;
        }
        let mult = wave_multiplier(self.players[self.active_player].wave);
        // Count remaining missiles 1 at a time
        let mut ticked = false;
        for b in 0..3 {
            if self.players[self.active_player].bases[b].ammo > 0 {
                self.players[self.active_player].bases[b].ammo -= 1;
                self.tally_missiles_done += 1;
                self.add_score(5 * mult);
                self.audio.play_tally_tick();
                self.tally_timer = 3;
                ticked = true;
                break;
            }
        }
        if ticked {
            return;
        }

        // Count surviving cities
        let total_cities = self.players[self.active_player].cities.iter().filter(|&&c| c).count() as u32;
        if self.tally_cities_done < total_cities {
            self.tally_cities_done += 1;
            self.add_score(100 * mult);
            self.audio.play_tally_tick();
            self.tally_timer = 14;
            return;
        }

        // Check if player still has any surviving cities or banked bonus city
        let has_city = {
            let p = &self.players[self.active_player];
            p.cities.iter().any(|&c| c) || p.bonus_cities_banked > 0
        };
        if !has_city {
            self.state = GameState::TheEnd;
            self.state_timer = THE_END_FRAMES;
            self.audio.play_the_end_blast();
        } else {
            self.players[self.active_player].wave += 1;
            if self.num_players == 2 {
                let other = 1 - self.active_player;
                let other_alive = self.players[other].cities.iter().any(|&c| c)
                    || self.players[other].bonus_cities_banked > 0;
                if other_alive {
                    self.active_player = other;
                }
            }
            self.prepare_wave();
        }
    }

    fn record_high_score(&mut self) {
        let p = &self.players[self.active_player];
        self.high_scores.push(HighScoreEntry {
            initials: self.hs_initials,
            score: p.score,
            wave: p.wave,
        });
        self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
        self.high_scores.truncate(8);
        if let Some(top) = self.high_scores.first() {
            if top.score > self.high_score {
                self.high_score = top.score;
            }
        }
    }

    fn update_attract(&mut self) {
        self.attract_timer = (self.attract_timer + 1) % ATTRACT_FRAMES;
        let phase = self.attract_timer;
        if phase == 0 {
            self.attract_round = self.attract_round.wrapping_add(1);
            self.logo_holes.clear();
        }

        if phase < LOGO_FRAMES {
            if (60..280).contains(&phase) && phase % 6 == 0 {
                let x = 24.0 + (self.next_rand() % 208) as f32;
                let y = 62.0 + (self.next_rand() % 92) as f32;
                self.logo_holes.push((x, y));
                self.attract_logo_blasts.push(Explosion {
                    x,
                    y,
                    radius: 2.0,
                    max_radius: 9.0,
                    expanding: true,
                    active: true,
                });
            }
            for ex in &mut self.attract_logo_blasts {
                step_blast(ex);
            }
            self.attract_logo_blasts.retain(|e| e.active);
        } else if phase < DEMO_END {
            if phase == LOGO_FRAMES {
                self.players[0].cities = [true; 6];
                self.players[0].bases = new_bases();
                self.players[0].wave = 1;
                self.friendly_missiles.clear();
                self.enemy_missiles.clear();
                self.aircraft.clear();
                self.explosions.clear();
                self.attract_logo_blasts.clear();
                self.cursor_x = 127.0;
                self.cursor_y = 151.0;
                self.attract_ai_cd = 16;
            }

            // Keep spawning incoming red ICBMs + splitting MIRVs + occasional aircraft
            if phase % 180 == 1 && self.enemy_missiles.len() < 6 {
                let batch = 2 + (self.next_rand() % 3) as usize;
                for _ in 0..batch {
                    let sx = 16.0 + (self.next_rand() % (WIDTH as u64 - 32)) as f32;
                    let can_split = (self.next_rand() % 3) == 0;
                    self.spawn_enemy_missile_from(sx, 12.0, can_split);
                }
            }
            if phase == 900 && self.aircraft.is_empty() {
                self.aircraft.push(Aircraft {
                    kind: AircraftKind::Bomber,
                    x: -10.0,
                    y: 58.0,
                    vx: AIRCRAFT_SPEED,
                    drop_cd: 65,
                    active: true,
                });
            }

            // AI Defender: track lowest incoming warhead, predict intercept point, fire counter-missile
            if let Some(target) = self
                .enemy_missiles
                .iter()
                .filter(|m| m.active && m.y > 22.0 && m.y < BASE_TOP_Y - 24.0)
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .cloned()
            {
                let lead_x = (target.x + target.vx * 24.0).clamp(16.0, WIDTH as f32 - 16.0);
                let lead_y = (target.y + target.vy * 24.0).clamp(32.0, BASE_TOP_Y - 26.0);
                self.cursor_x += (lead_x - self.cursor_x) * 0.22;
                self.cursor_y += (lead_y - self.cursor_y) * 0.22;

                // Wait for the missile to come well down, as the arcade's demo does.
                if target.y < 60.0 {
                    self.attract_ai_cd = self.attract_ai_cd.max(1);
                }
                if self.attract_ai_cd > 0 {
                    self.attract_ai_cd -= 1;
                } else if (self.cursor_x - lead_x).abs() < 12.0 && (self.cursor_y - lead_y).abs() < 12.0 {
                    // Pick nearest alive base with ammo; refill if all depleted in demo
                    let any_ammo = self.players[0].bases.iter().any(|b| b.alive && b.ammo > 0);
                    if !any_ammo {
                        for b in &mut self.players[0].bases {
                            if b.alive {
                                b.ammo = 10;
                            }
                        }
                    }
                    let cx = self.cursor_x;
                    if let Some((best_idx, _)) = self.players[0]
                        .bases
                        .iter()
                        .enumerate()
                        .filter(|(_, b)| b.alive && b.ammo > 0)
                        .min_by(|(_, a), (_, b)| (a.x - cx).abs().total_cmp(&(b.x - cx).abs()))
                    {
                        self.players[0].bases[best_idx].ammo -= 1;
                        let sx = self.players[0].bases[best_idx].x;
                        let sy = LAUNCH_Y;
                        let speed = if best_idx == 1 { CENTER_SPEED } else { SIDE_SPEED };
                        self.friendly_missiles.push(FriendlyMissile {
                            start_x: sx,
                            start_y: sy,
                            x: sx,
                            y: sy,
                            target_x: self.cursor_x,
                            target_y: self.cursor_y,
                            speed,
                            active: true,
                        });
                        self.attract_ai_cd = 26;
                    }
                }
            }

            // Step friendly missiles
            for m in &mut self.friendly_missiles {
                if !m.active {
                    continue;
                }
                let ddx = m.target_x - m.x;
                let ddy = m.target_y - m.y;
                let dist = (ddx * ddx + ddy * ddy).sqrt();
                if dist <= m.speed {
                    m.active = false;
                    self.explosions.push(Explosion {
                        x: m.target_x,
                        y: m.target_y,
                        radius: 2.0,
                        max_radius: BLAST_PEAK,
                        expanding: true,
                        active: true,
                    });
                } else {
                    m.x += (ddx / dist) * m.speed;
                    m.y += (ddy / dist) * m.speed;
                }
            }
            self.friendly_missiles.retain(|m| m.active);

            // Step aircraft
            let mut drops = Vec::new();
            for ac in &mut self.aircraft {
                if !ac.active {
                    continue;
                }
                ac.x += ac.vx;
                if ac.x < -20.0 || ac.x > WIDTH as f32 + 20.0 {
                    ac.active = false;
                } else if ac.drop_cd > 0 {
                    ac.drop_cd -= 1;
                } else if ac.x > 30.0 && ac.x < WIDTH as f32 - 30.0 {
                    ac.drop_cd = 95;
                    drops.push((ac.x, ac.y + 4.0));
                }
            }
            for (ax, ay) in drops {
                self.spawn_enemy_missile_from(ax, ay, false);
            }

            // Step enemy missiles & MIRV splits
            let mut splits = Vec::new();
            for em in &mut self.enemy_missiles {
                if !em.active {
                    continue;
                }
                em.x += em.vx;
                em.y += em.vy;
                if em.can_split && em.y >= em.split_y {
                    em.can_split = false;
                    splits.push((em.x, em.y));
                }
                if em.y >= BASE_TOP_Y {
                    em.active = false;
                    for ci in 0..6 {
                        if self.players[0].cities[ci] && (em.x - CITY_XS[ci]).abs() <= 11.0 {
                            self.players[0].cities[ci] = false;
                        }
                    }
                    self.explosions.push(Explosion {
                        x: em.x,
                        y: BASE_TOP_Y,
                        radius: 3.0,
                        max_radius: BLAST_PEAK,
                        expanding: true,
                        active: true,
                    });
                }
            }
            for (sx, sy) in splits {
                self.spawn_enemy_missile_from(sx, sy, false);
            }

            // Step explosions & intercept enemies
            for ex in &mut self.explosions {
                step_blast(ex);
                let radius = blast_radius(ex);
                for em in &mut self.enemy_missiles {
                    if em.active {
                        let dx2 = em.x - ex.x;
                        let dy2 = em.y - ex.y;
                        if dx2 * dx2 + dy2 * dy2 <= radius * radius {
                            em.active = false;
                        }
                    }
                }
                for ac in &mut self.aircraft {
                    if ac.active {
                        let dx2 = ac.x - ex.x;
                        let dy2 = ac.y - ex.y;
                        if dx2 * dx2 + dy2 * dy2 <= (radius + 5.0) * (radius + 5.0) {
                            ac.active = false;
                        }
                    }
                }
            }
            self.enemy_missiles.retain(|m| m.active);
            self.aircraft.retain(|a| a.active);
            self.explosions.retain(|e| e.active);
        } else {
            // Phase C: High Score table; let any leftover explosions fade cleanly
            for ex in &mut self.explosions {
                ex.radius -= 0.5;
                if ex.radius <= 0.5 {
                    ex.active = false;
                }
            }
            self.explosions.retain(|e| e.active);
        }
    }
}

impl Default for MissileGame {
    fn default() -> Self {
        Self::new(true)
    }
}
