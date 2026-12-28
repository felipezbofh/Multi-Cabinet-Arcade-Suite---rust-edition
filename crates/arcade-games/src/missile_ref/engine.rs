#![allow(dead_code, unused_imports, clippy::all)]
use crate::missile_ref::assets::{
    glyph_rows, WaveColors, BOMBER_SPRITE, CITY_RUIN, CITY_SPRITE, COL_BLACK, COL_CYAN, COL_GREEN,
    COL_MAGENTA, COL_RED, COL_WHITE, COL_YELLOW, SATELLITE_SPRITE, WAVE_SCHEMES,
};
use crate::missile_ref::audio::{MissileAudio, SAMPLES_PER_FRAME};

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 231;
pub const GROUND_Y: f32 = 212.0;
pub const BASE_XS: [f32; 3] = [22.0, 128.0, 234.0];
pub const BASE_TOP_Y: f32 = 202.0;
pub const CITY_XS: [f32; 6] = [48.0, 74.0, 100.0, 156.0, 182.0, 208.0];
pub const CITY_Y: f32 = 208.0;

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
    (12 + (wave as u16) * 4).min(38)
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
        spawn_cd: 25,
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
            HighScoreEntry { initials: ['D', 'F', 'N'], score: 25_000, wave: 7 },
            HighScoreEntry { initials: ['C', 'M', 'D'], score: 18_500, wave: 5 },
            HighScoreEntry { initials: ['A', 'T', 'R'], score: 12_000, wave: 4 },
            HighScoreEntry { initials: ['S', 'I', 'L'], score: 8_000, wave: 3 },
            HighScoreEntry { initials: ['I', 'C', 'B'], score: 4_500, wave: 2 },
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
            attract_logo_blasts: vec![
                Explosion { x: 64.0, y: 82.0, radius: 7.0, max_radius: 13.0, expanding: true, active: true },
                Explosion { x: 158.0, y: 112.0, radius: 10.0, max_radius: 14.0, expanding: true, active: true },
                Explosion { x: 104.0, y: 134.0, radius: 5.0, max_radius: 11.0, expanding: true, active: true },
                Explosion { x: 196.0, y: 78.0, radius: 8.0, max_radius: 12.0, expanding: false, active: true },
            ],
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

    fn scheme(&self) -> WaveColors {
        let wave = self.active().wave;
        let idx = ((wave.saturating_sub(1)) / 2) as usize % WAVE_SCHEMES.len();
        WAVE_SCHEMES[idx]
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
        self.cursor_x = (WIDTH as f32) * 0.5;
        self.cursor_y = 110.0;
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
        p.spawn_cd = 25;
        p.aircraft_cd = 160;
        self.friendly_missiles.clear();
        self.enemy_missiles.clear();
        self.aircraft.clear();
        self.explosions.clear();
        self.state = GameState::WaveIntro;
        self.state_timer = 70;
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
                        && (self.high_scores.len() < 5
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
        self.last_audio_samples = self.audio.step_frame(aircraft_active);
        self.render();
    }

    pub fn fire_from_base(&mut self, base_idx: usize) -> bool {
        let p = &mut self.players[self.active_player];
        if !p.bases[base_idx].alive || p.bases[base_idx].ammo == 0 {
            return false;
        }
        p.bases[base_idx].ammo -= 1;
        let low = p.bases[base_idx].ammo <= 3 && p.bases[base_idx].ammo > 0;
        let sx = p.bases[base_idx].x;
        let sy = p.bases[base_idx].y;
        let speed = if base_idx == 1 { 5.4 } else { 3.6 }; // Center base DELTA shoots fastest!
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
        if low {
            self.audio.play_low_ammo();
        } else {
            self.audio.play_launch();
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
                    max_radius: 16.0,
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
                    max_radius: 17.0,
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
            if ex.expanding {
                ex.radius += 0.48;
                if ex.radius >= ex.max_radius {
                    ex.expanding = false;
                }
            } else {
                ex.radius -= 0.42;
                if ex.radius <= 0.5 {
                    ex.active = false;
                }
            }

            for em in &mut self.enemy_missiles {
                if !em.active {
                    continue;
                }
                let dx2 = em.x - ex.x;
                let dy2 = em.y - ex.y;
                if dx2 * dx2 + dy2 * dy2 <= ex.radius * ex.radius {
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
                if dx2 * dx2 + dy2 * dy2 <= (ex.radius + 5.0) * (ex.radius + 5.0) {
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
                let batch = (1 + (self.next_rand() % 3) as u16)
                    .min(self.players[self.active_player].wave_icbms_left);
                for _ in 0..batch {
                    let sx = 14.0 + (self.next_rand() % (WIDTH as u64 - 28)) as f32;
                    let can_split = (self.next_rand() % 5) == 0 && wave >= 2;
                    self.spawn_enemy_missile_from(sx, 16.0, can_split);
                }
                self.players[self.active_player].wave_icbms_left -= batch;
                let base_cd = 95_u16.saturating_sub((wave as u16).saturating_mul(6)).max(38);
                self.players[self.active_player].spawn_cd = base_cd;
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
                let vx = if from_left { 0.85 } else { -0.85 };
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
        let speed = (0.36 + (wave.min(10) as f32) * 0.055).min(1.05);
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
                self.audio.play_tally_tick(self.tally_missiles_done);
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
            self.audio.play_tally_tick(12 + self.tally_cities_done * 2);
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
            self.state_timer = 110;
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

    fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, rgb: [u8; 3]) {
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.put_px(x, y, rgb);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn draw_circle_filled(&mut self, cx: i32, cy: i32, r: i32, rgb: [u8; 3]) {
        let r2 = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    self.put_px(cx + dx, cy + dy, rgb);
                }
            }
        }
    }

    fn draw_char(&mut self, x: i32, y: i32, ch: char, rgb: [u8; 3]) {
        let rows = glyph_rows(ch);
        for (ry, bits) in rows.iter().enumerate() {
            for cx in 0..5 {
                if (bits & (1 << (4 - cx))) != 0 {
                    self.put_px(x + cx, y + ry as i32, rgb);
                }
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, rgb: [u8; 3]) {
        for (i, ch) in text.chars().enumerate() {
            self.draw_char(x + (i as i32) * 6, y, ch, rgb);
        }
    }

    fn draw_text_centered(&mut self, y: i32, text: &str, rgb: [u8; 3]) {
        let w = (text.chars().count() as i32) * 6;
        self.draw_text((WIDTH as i32 - w) / 2, y, text, rgb);
    }

    fn render(&mut self) {
        self.framebuffer.fill(0);
        for i in (3..self.framebuffer.len()).step_by(4) {
            self.framebuffer[i] = 255;
        }

        if self.state == GameState::Attract {
            self.render_attract();
            return;
        }

        self.render_hud();

        self.render_terrain_cities_bases();
        self.render_trails_and_aircraft();
        self.render_explosions();
        self.render_crosshair();

        match self.state {
            GameState::WaveIntro => {
                let mult = wave_multiplier(self.active().wave);
                let wmsg = format!("PLAYER {}   WAVE {}", self.active_player + 1, self.active().wave);
                self.draw_text_centered(84, &wmsg, COL_YELLOW);
                self.draw_text_centered(98, &format!("{}X POINTS", mult), COL_CYAN);
                self.draw_text_centered(112, "DEFEND CITIES", COL_RED);
            }
            GameState::WaveTally => {
                let mult = wave_multiplier(self.active().wave);
                self.draw_text_centered(66, "BONUS POINTS", COL_RED);
                self.draw_text_centered(84, &format!("MISSILES  {:>2} X {}", self.tally_missiles_done, 5 * mult), COL_CYAN);
                self.draw_text_centered(100, &format!("CITIES    {:>2} X {}", self.tally_cities_done, 100 * mult), COL_YELLOW);
            }
            GameState::TheEnd => {
                // Iconic flashing circular blast + THE END
                let cycle = [COL_RED, COL_YELLOW, COL_WHITE, COL_CYAN, COL_MAGENTA];
                for ring in [56, 48, 40, 32, 24, 16] {
                    let col = cycle[((self.frame_count as usize / 3) + ring as usize / 8) % cycle.len()];
                    self.draw_circle_filled(WIDTH as i32 / 2, 108, ring, col);
                }
                self.fill_rect(88, 101, 80, 15, COL_BLACK);
                self.draw_text_centered(105, "THE END", COL_WHITE);
            }
            GameState::HighScoreEntry => {
                self.render_high_score_entry();
            }
            _ => {}
        }
    }

    fn render_hud(&mut self) {
        let sc = self.scheme();
        self.draw_text(10, 3, "1UP", sc.hud);
        self.draw_text(108, 3, "HIGH", sc.hud);
        self.draw_text(224, 3, "2UP", sc.hud);

        let p1 = format!("{:>6}", self.players[0].score);
        let hi = format!("{:>6}", self.high_score);
        let p2 = if self.num_players == 2 {
            format!("{:>6}", self.players[1].score)
        } else {
            "      ".to_string()
        };
        self.draw_text(2, 12, &p1, sc.friendly_trail);
        self.draw_text(104, 12, &hi, COL_YELLOW);
        self.draw_text(210, 12, &p2, sc.friendly_trail);
    }

    fn render_terrain_cities_bases(&mut self) {
        let sc = self.scheme();
        // Flat baseline + 3 raised missile mounds
        self.fill_rect(0, GROUND_Y as i32, WIDTH as i32, HEIGHT as i32 - GROUND_Y as i32, sc.ground);
        for &bx in &BASE_XS {
            let cx = bx as i32;
            for r in 0..10 {
                let half = 8 + r;
                self.fill_rect(cx - half, BASE_TOP_Y as i32 + r, half * 2, 1, sc.ground);
            }
        }

        // 6 Cities
        let cities = self.players[self.active_player].cities;
        for (i, &cx) in CITY_XS.iter().enumerate() {
            let x0 = cx as i32 - 8;
            if cities[i] {
                for ry in 0..10 {
                    for rx in 0..16 {
                        let v = CITY_SPRITE[ry][rx];
                        if v == 1 {
                            self.put_px(x0 + rx as i32, CITY_Y as i32 - 5 + ry as i32, sc.city_base);
                        } else if v == 2 {
                            self.put_px(x0 + rx as i32, CITY_Y as i32 - 5 + ry as i32, sc.city_trim);
                        }
                    }
                }
            } else {
                for ry in 0..5 {
                    for rx in 0..16 {
                        if CITY_RUIN[ry][rx] != 0 {
                            self.put_px(x0 + rx as i32, CITY_Y as i32 + ry as i32, sc.hud);
                        }
                    }
                }
            }
        }

        // 3 Bases missile stacks (`1+2+3+4` = 10 missiles)
        let bases = self.players[self.active_player].bases.clone();
        for b in &bases {
            if !b.alive {
                continue;
            }
            let mut drawn = 0_u8;
            let bx = b.x as i32;
            let by = b.y as i32 + 2;
            'rows: for row in 0..4 {
                let cols = row + 1;
                let y = by + row * 4;
                for c in 0..cols {
                    if drawn >= b.ammo {
                        break 'rows;
                    }
                    let x = bx - (cols - 1) * 2 + c * 4;
                    self.fill_rect(x, y, 2, 3, sc.silo_missile);
                    self.put_px(x, y - 1, COL_WHITE);
                    drawn += 1;
                }
            }
            if b.ammo == 0 {
                self.draw_text(bx - 9, GROUND_Y as i32 + 9, "OUT", COL_RED);
            } else if b.ammo <= 3 && (self.frame_count / 12) % 2 == 0 {
                self.draw_text(bx - 9, GROUND_Y as i32 + 9, "LOW", COL_RED);
            }
        }

        // Bottom credit / mode indicator
        let mode = if self.free_play {
            format!("WAVE {}  FREE PLAY", self.active().wave)
        } else {
            format!("WAVE {}  CR {:02}", self.active().wave, self.credits)
        };
        self.draw_text_centered(222, &mode, COL_BLACK);
    }

    fn render_trails_and_aircraft(&mut self) {
        let sc = self.scheme();

        // Friendly missile trails + target X markers
        let fm = self.friendly_missiles.clone();
        for m in &fm {
            self.draw_line(
                m.start_x as i32,
                m.start_y as i32,
                m.x as i32,
                m.y as i32,
                sc.friendly_trail,
            );
            self.put_px(m.x as i32, m.y as i32, COL_WHITE);
            let tx = m.target_x as i32;
            let ty = m.target_y as i32;
            self.put_px(tx - 1, ty - 1, sc.friendly_trail);
            self.put_px(tx + 1, ty + 1, sc.friendly_trail);
            self.put_px(tx - 1, ty + 1, sc.friendly_trail);
            self.put_px(tx + 1, ty - 1, sc.friendly_trail);
        }

        // Enemy ICBM trails + Smart Bombs
        let em = self.enemy_missiles.clone();
        for m in &em {
            self.draw_line(
                m.start_x as i32,
                m.start_y as i32,
                m.x as i32,
                m.y as i32,
                sc.enemy_trail,
            );
            let mx = m.x as i32;
            let my = m.y as i32;
            if m.kind == EnemyKind::SmartBomb {
                let col = if (self.frame_count / 3) % 2 == 0 { COL_WHITE } else { COL_CYAN };
                self.fill_rect(mx - 1, my - 1, 3, 3, col);
                self.put_px(mx, my - 2, COL_YELLOW);
                self.put_px(mx, my + 2, COL_YELLOW);
            } else {
                self.put_px(mx, my, COL_WHITE);
            }
        }

        // Bombers & Satellites
        let acs = self.aircraft.clone();
        for ac in &acs {
            let ax = ac.x as i32;
            let ay = ac.y as i32;
            match ac.kind {
                AircraftKind::Bomber => {
                    let flip = ac.vx < 0.0;
                    for r in 0..8 {
                        for c in 0..14 {
                            let sx = if flip { 13 - c } else { c };
                            let v = BOMBER_SPRITE[r][sx];
                            if v == 1 {
                                self.put_px(ax - 7 + c as i32, ay - 4 + r as i32, sc.bomber);
                            } else if v == 2 {
                                self.put_px(ax - 7 + c as i32, ay - 4 + r as i32, COL_YELLOW);
                            }
                        }
                    }
                }
                AircraftKind::Satellite => {
                    for r in 0..10 {
                        for c in 0..10 {
                            let v = SATELLITE_SPRITE[r][c];
                            if v == 1 {
                                self.put_px(ax - 5 + c as i32, ay - 5 + r as i32, sc.bomber);
                            } else if v == 2 {
                                self.put_px(ax - 5 + c as i32, ay - 5 + r as i32, COL_CYAN);
                            }
                        }
                    }
                }
            }
        }
    }

    fn render_explosions(&mut self) {
        let cycle = [COL_WHITE, COL_YELLOW, COL_RED, COL_CYAN, COL_MAGENTA, COL_GREEN];
        let exps = self.explosions.clone();
        for (i, ex) in exps.iter().enumerate() {
            let r = ex.radius.round().max(1.0) as i32;
            let col = cycle[((self.frame_count as usize / 2) + i) % cycle.len()];
            self.draw_circle_filled(ex.x as i32, ex.y as i32, r, col);
        }
    }

    fn render_crosshair(&mut self) {
        if self.state != GameState::Playing {
            return;
        }
        let cx = self.cursor_x as i32;
        let cy = self.cursor_y as i32;
        let col = if (self.frame_count / 4) % 2 == 0 { COL_WHITE } else { COL_CYAN };
        for d in -4..=4 {
            if d != 0 {
                self.put_px(cx + d, cy, col);
                self.put_px(cx, cy + d, col);
            }
        }
    }

    fn update_attract(&mut self) {
        self.attract_timer = (self.attract_timer + 1) % 1200;
        let phase = self.attract_timer;

        if phase < 300 {
            // Phase A: Giant pixel-block "MISSILE COMMAND" logo blasted by neon explosions
            if phase % 8 == 0 && self.attract_logo_blasts.len() < 16 {
                let bx = 18.0 + (self.next_rand() % (WIDTH as u64 - 36)) as f32;
                let by = 48.0 + (self.next_rand() % 116) as f32;
                let max_r = 7.0 + (self.next_rand() % 8) as f32;
                self.attract_logo_blasts.push(Explosion {
                    x: bx,
                    y: by,
                    radius: 2.0,
                    max_radius: max_r,
                    expanding: true,
                    active: true,
                });
            }
            for ex in &mut self.attract_logo_blasts {
                if ex.expanding {
                    ex.radius += 0.45;
                    if ex.radius >= ex.max_radius {
                        ex.expanding = false;
                    }
                } else {
                    ex.radius -= 0.40;
                    if ex.radius <= 0.6 {
                        ex.active = false;
                    }
                }
            }
            self.attract_logo_blasts.retain(|e| e.active);
        } else if phase < 900 {
            // Phase B: Live animated AI city-defense demo
            if phase == 300 {
                self.players[0].cities = [true; 6];
                self.players[0].bases = new_bases();
                self.players[0].wave = 1;
                self.friendly_missiles.clear();
                self.enemy_missiles.clear();
                self.aircraft.clear();
                self.explosions.clear();
                self.cursor_x = 128.0;
                self.cursor_y = 100.0;
                self.attract_ai_cd = 16;
                for i in 0..4 {
                    let sx = 32.0 + i as f32 * 64.0 + (self.next_rand() % 20) as f32;
                    self.spawn_enemy_missile_from(sx, 16.0, i % 2 == 0);
                }
            }

            // Keep spawning incoming red ICBMs + splitting MIRVs + occasional aircraft
            if phase % 52 == 0 && self.enemy_missiles.len() < 9 {
                let batch = 1 + (self.next_rand() % 2) as usize;
                for _ in 0..batch {
                    let sx = 16.0 + (self.next_rand() % (WIDTH as u64 - 32)) as f32;
                    let can_split = (self.next_rand() % 3) == 0;
                    self.spawn_enemy_missile_from(sx, 16.0, can_split);
                }
            }
            if phase == 460 && self.aircraft.is_empty() {
                self.aircraft.push(Aircraft {
                    kind: AircraftKind::Bomber,
                    x: -10.0,
                    y: 58.0,
                    vx: 0.9,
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
                        let sy = self.players[0].bases[best_idx].y;
                        let speed = if best_idx == 1 { 5.4 } else { 3.6 };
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
                        max_radius: 16.0,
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
                        max_radius: 15.0,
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
                if ex.expanding {
                    ex.radius += 0.48;
                    if ex.radius >= ex.max_radius {
                        ex.expanding = false;
                    }
                } else {
                    ex.radius -= 0.42;
                    if ex.radius <= 0.5 {
                        ex.active = false;
                    }
                }
                for em in &mut self.enemy_missiles {
                    if em.active {
                        let dx2 = em.x - ex.x;
                        let dy2 = em.y - ex.y;
                        if dx2 * dx2 + dy2 * dy2 <= ex.radius * ex.radius {
                            em.active = false;
                        }
                    }
                }
                for ac in &mut self.aircraft {
                    if ac.active {
                        let dx2 = ac.x - ex.x;
                        let dy2 = ac.y - ex.y;
                        if dx2 * dx2 + dy2 * dy2 <= (ex.radius + 5.0) * (ex.radius + 5.0) {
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

    fn draw_block_text_centered(&mut self, y: i32, text: &str, scale: i32, rgb: [u8; 3]) {
        let len = text.chars().count() as i32;
        let char_w = 5 * scale + scale;
        let total_w = len * char_w - scale;
        let start_x = (WIDTH as i32 - total_w) / 2;
        for (i, ch) in text.chars().enumerate() {
            let rows = glyph_rows(ch);
            let cx0 = start_x + (i as i32) * char_w;
            for (ry, bits) in rows.iter().enumerate() {
                for cx in 0..5 {
                    if (bits & (1 << (4 - cx))) != 0 {
                        self.fill_rect(
                            cx0 + cx * scale,
                            y + (ry as i32) * scale,
                            scale,
                            scale,
                            rgb,
                        );
                    }
                }
            }
        }
    }

    fn render_attract(&mut self) {
        let phase = self.attract_timer;
        let blink = (self.frame_count / 24) % 2 == 0;
        let prompt = if self.free_play {
            "PRESS 1P OR 2P START"
        } else if self.credits == 0 {
            "INSERT COIN"
        } else {
            "PRESS 1P OR 2P START"
        };

        if phase < 300 {
            // Phase A: Iconic MAME f_0001 giant blue pixel-block "MISSILE COMMAND" blasted by neon explosions!
            let logo_blue = [0, 72, 255];
            self.draw_block_text_centered(52, "MISSILE", 5, logo_blue);
            self.draw_block_text_centered(104, "COMMAND", 5, logo_blue);

            let blast_cycle = [COL_MAGENTA, COL_YELLOW, COL_CYAN, COL_WHITE, COL_MAGENTA];
            let blasts = self.attract_logo_blasts.clone();
            for (i, ex) in blasts.iter().enumerate() {
                let r = ex.radius.round().max(1.0) as i32;
                let col = blast_cycle[((self.frame_count as usize / 2) + i) % blast_cycle.len()];
                self.draw_circle_filled(ex.x as i32, ex.y as i32, r, col);
            }

            if self.free_play {
                self.draw_text_centered(186, "FREE PLAY", COL_YELLOW);
            }
            if blink {
                self.draw_text_centered(202, prompt, COL_CYAN);
            }
        } else if phase < 900 {
            // Phase B: Live animated AI city-defense demo (MAME f_0004 / f_0010 style)
            self.render_hud();
            self.render_terrain_cities_bases();
            self.render_trails_and_aircraft();
            self.render_explosions();

            // Draw AI crosshair
            let cx = self.cursor_x as i32;
            let cy = self.cursor_y as i32;
            let col = if (self.frame_count / 4) % 2 == 0 { COL_CYAN } else { COL_WHITE };
            for d in -4..=4 {
                if d != 0 {
                    self.put_px(cx + d, cy, col);
                    self.put_px(cx, cy + d, col);
                }
            }

            // Iconic "DEFEND" / "CITIES" label with downward red arrows above the 6 cities
            if phase < 620 {
                self.draw_text(52, 166, "DEFEND", [0, 72, 255]);
                self.draw_text(162, 166, "CITIES", [0, 72, 255]);
                for &city_x in &CITY_XS {
                    let ax = city_x as i32;
                    self.fill_rect(ax - 2, 182, 5, 5, COL_RED);
                    self.fill_rect(ax - 1, 187, 3, 2, COL_RED);
                    self.put_px(ax, 189, COL_RED);
                }
            }

            if blink {
                self.draw_text_centered(26, prompt, COL_YELLOW);
            }
        } else {
            // Phase C: High Score table & Scoring showcase (zero Atari/1980 copyright)
            self.render_hud();
            let sc = self.scheme();
            self.render_terrain_cities_bases();
            self.render_explosions();

            self.fill_rect(30, 30, 196, 158, COL_BLACK);
            self.draw_text_centered(38, "MISSILE COMMAND", COL_YELLOW);

            self.draw_text(42, 58, "ICBM           25 PTS", sc.friendly_trail);
            self.draw_text(42, 69, "SATELLITE/JET 100 PTS", COL_MAGENTA);
            self.draw_text(42, 80, "SMART BOMB    125 PTS", COL_CYAN);
            self.draw_text(42, 91, "BONUS CITY  10000 PTS", COL_GREEN);

            self.draw_text_centered(107, "HIGH SCORES", COL_RED);
            let top5: Vec<(String, u32, u32)> = self
                .high_scores
                .iter()
                .take(5)
                .map(|e| (e.initials.iter().collect(), e.score, e.wave))
                .collect();
            for (i, (init, sc_val, wv)) in top5.iter().enumerate() {
                let line = format!("{}. {}  {:>6} W{}", i + 1, init, sc_val, wv);
                self.draw_text(
                    48,
                    120 + (i as i32) * 10,
                    &line,
                    if i == 0 { COL_YELLOW } else { COL_WHITE },
                );
            }

            if blink {
                self.draw_text_centered(176, prompt, COL_CYAN);
            }
        }
    }

    fn render_high_score_entry(&mut self) {
        self.fill_rect(34, 76, 188, 86, COL_BLACK);
        self.draw_text_centered(84, "NEW HIGH SCORE!", COL_YELLOW);
        self.draw_text_centered(98, "ENTER INITIALS", COL_CYAN);
        for i in 0..3 {
            let x = 104 + (i as i32) * 20;
            let col = if i == self.hs_cursor { COL_RED } else { COL_WHITE };
            self.draw_char(x, 120, self.hs_initials[i], col);
            if i == self.hs_cursor && (self.frame_count / 10) % 2 == 0 {
                self.fill_rect(x, 130, 6, 2, COL_YELLOW);
            }
        }
        self.draw_text_centered(146, "FIRE TO CONFIRM", COL_WHITE);
    }
}

impl Default for MissileGame {
    fn default() -> Self {
        Self::new(true)
    }
}
