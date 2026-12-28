#![allow(dead_code, unused_imports, clippy::all)]
//! Standalone native Star Wars 3D color-vector arcade engine (`768x640` Amplifone RGB).
//!
//! Implements all three iconic first-person X-Wing combat phases:
//!   1. **Space Dogfight** against Imperial TIE Fighters & Darth Vader's TIE Advanced x1
//!   2. **Death Star Surface** low-altitude run across Laser Towers & Armored Bunkers
//!   3. **Equatorial Trench Run** weaving past 3D Catwalk Girders & Gun Turrets to fire
//!      Proton Torpedoes into the Thermal Exhaust Port and detonate the Death Star!
//!
//! Zero external ROMs or asset files are used at build time or runtime.
//! Defaults to Free Play, no company/copyright/year on Title/Attract screens, and automatic
//! Apple Metal GPU compute offload (`GpuAccelerator`) with seamless CPU software fallback.

use std::f32::consts::TAU;

use crate::starwars_ref::assets::{
    build_catwalk_beam_edges, death_star_unit_edges, exhaust_port_edges, fireball_edges,
    glyph_for_char, laser_tower_base_edges, laser_tower_top_edges, star_destroyer_edges,
    star_wars_logo_segs, surface_bunker_edges, tie_fighter_edges, trench_turret_edges,
    vader_tie_advanced_edges, Edge3D, LogoSeg, COL_BLUE, COL_CYAN, COL_GREEN, COL_MAGENTA,
    COL_ORANGE, COL_RED, COL_SILVER, COL_WHITE, COL_YELLOW, FONT_CHAR_ADVANCE, SHIELD_ICON_SEGS,
    STR_1_COIN_1_PLAY, STR_ENTER_INITIALS, STR_FREE_PLAY, STR_GAME_OVER, STR_PRESS_START,
    STR_REBEL_PILOTS, STR_SELECT_WAVE, STR_USE_THE_FORCE,
};
use crate::starwars_ref::audio::StarWarsAudio;
use crate::starwars_ref::gpu::GpuAccelerator;

pub const WIDTH: usize = 768;
pub const HEIGHT: usize = 640;

pub const CENTER_X: f32 = 384.0;
pub const CENTER_Y: f32 = 340.0;
pub const FOCAL: f32 = 410.0;
pub const Z_NEAR: f32 = 8.0;

pub const STARTING_SHIELDS: i32 = 6;
pub const MAX_SHIELDS: i32 = 8;

pub const TRENCH_HALF_W: f32 = 120.0;
pub const TRENCH_FLOOR_Y: f32 = -82.0;
pub const TRENCH_CEIL_Y: f32 = 88.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameInputs {
    /// Analog flight-yoke horizontal deflection in `[-1.0, 1.0]`.
    pub aim_dx: f32,
    /// Analog flight-yoke vertical deflection in `[-1.0, 1.0]` (`+1.0` = aim up).
    pub aim_dy: f32,
    /// Optional normalized mouse flight-yoke cursor in `[0.0, 1.0] x [0.0, 1.0]`.
    pub pointer_norm: Option<(f32, f32)>,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    /// Primary X-Wing trigger (fires converging quad-lasers, and also fires Proton Torpedoes
    /// when locked onto the Thermal Exhaust Port in the Trench).
    pub fire: bool,
    /// Dedicated Proton Torpedo thumb button.
    pub torpedo: bool,
    pub coin1: bool,
    pub coin2: bool,
    pub start1: bool,
    pub start2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Attract,
    WaveSelect,
    Playing,
    HighScoreEntry,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionPhase {
    SpaceDogfight,
    SurfaceApproach,
    TrenchRun,
    DeathStarExplosion,
}

impl MissionPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::SpaceDogfight => "SPACE DOGFIGHT",
            Self::SurfaceApproach => "DEATH STAR SURFACE",
            Self::TrenchRun => "TRENCH RUN",
            Self::DeathStarExplosion => "DEATH STAR DESTROYED",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub score: u32,
    pub wave: u32,
}

#[derive(Clone, Debug)]
pub struct TieShip {
    pub is_vader: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub roll: f32,
    pub yaw: f32,
    pub hp: i32,
    pub fire_cooldown: u16,
    pub phase_seed: f32,
}

#[derive(Clone, Debug)]
pub struct Fireball {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct QuadLaserSalvo {
    pub target_x: f32,
    pub target_y: f32,
    pub progress: f32,
    pub color_pair: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct ProtonTorpedo {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    LaserTower,
    Bunker,
}

#[derive(Clone, Debug)]
pub struct SurfaceObject {
    pub kind: SurfaceKind,
    pub x: f32,
    pub z: f32,
    pub top_alive: bool,
    pub fire_cooldown: u16,
}

#[derive(Clone, Debug)]
pub struct CatwalkBarrier {
    pub z: f32,
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
    pub edges: Vec<Edge3D>,
}

#[derive(Clone, Debug)]
pub struct TrenchTurret {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub alive: bool,
    pub fire_cooldown: u16,
}

#[derive(Clone, Copy, Debug)]
struct VectorDebris {
    pos: [f32; 3],
    vel: [f32; 3],
    dir: [f32; 3],
    len: f32,
    color: [u8; 3],
    ttl: u16,
    max_ttl: u16,
}

#[derive(Clone, Copy, Debug)]
struct Star3D {
    x: f32,
    y: f32,
    z: f32,
    color: [u8; 3],
}

struct CachedModels {
    tie: Vec<Edge3D>,
    vader: Vec<Edge3D>,
    star_destroyer: Vec<Edge3D>,
    death_star: Vec<Edge3D>,
    fireball: Vec<Edge3D>,
    tower_base: Vec<Edge3D>,
    tower_top: Vec<Edge3D>,
    bunker: Vec<Edge3D>,
    trench_turret: Vec<Edge3D>,
    exhaust_port: Vec<Edge3D>,
    logo: Vec<LogoSeg>,
}

impl CachedModels {
    fn new() -> Self {
        Self {
            tie: tie_fighter_edges(),
            vader: vader_tie_advanced_edges(),
            star_destroyer: star_destroyer_edges(),
            death_star: death_star_unit_edges(),
            fireball: fireball_edges(),
            tower_base: laser_tower_base_edges(),
            tower_top: laser_tower_top_edges(),
            bunker: surface_bunker_edges(),
            trench_turret: trench_turret_edges(),
            exhaust_port: exhaust_port_edges(),
            logo: star_wars_logo_segs(),
        }
    }
}

pub struct StarWarsGame {
    pub state: GameState,
    pub phase: MissionPhase,
    pub free_play: bool,
    pub credits: u8,
    pub num_players: usize,
    pub active_player: usize,
    pub player_scores: [u32; 2],
    pub player_waves: [u32; 2],
    pub player_shields: [i32; 2],
    pub score: u32,
    pub high_score: u32,
    pub wave: u32,
    pub shields: i32,
    pub high_scores: Vec<HighScoreEntry>,

    // Flight yoke & X-Wing cockpit kinematics
    pub cross_x: f32,
    pub cross_y: f32,
    pub ship_x: f32,
    pub ship_y: f32,
    pub cam_yaw: f32,
    pub cam_pitch: f32,

    // Wave select & high score initials UI
    pub wave_select_idx: usize,
    pub state_timer: u32,
    pub phase_timer: u32,
    pub banner_text: String,
    pub banner_timer: u16,
    pub shield_flash_timer: u8,
    pub invuln_timer: u8,
    pub hs_initials: [char; 3],
    pub hs_cursor: usize,

    // Combat entities
    pub ties: Vec<TieShip>,
    pub ties_destroyed: u32,
    pub tie_quota: u32,
    pub fireballs: Vec<Fireball>,
    pub lasers: Vec<QuadLaserSalvo>,
    pub laser_cooldown: u8,
    pub torpedoes: Vec<ProtonTorpedo>,
    pub torpedo_cooldown: u8,
    pub surface_objs: Vec<SurfaceObject>,
    pub towers_total: u32,
    pub towers_cleared: u32,
    pub surface_scroll: f32,
    pub trench_catwalks: Vec<CatwalkBarrier>,
    pub trench_turrets: Vec<TrenchTurret>,
    pub trench_scroll: f32,
    pub exhaust_port_z: f32,
    pub fired_lasers_in_trench: bool,

    // Visual effects & RNG
    debris: Vec<VectorDebris>,
    stars: Vec<Star3D>,
    rng_state: u32,
    pub frame_count: u64,

    // Edge detectors for button presses
    prev_coin1: bool,
    prev_coin2: bool,
    prev_start1: bool,
    prev_start2: bool,
    prev_left: bool,
    prev_right: bool,
    prev_up: bool,
    prev_down: bool,
    prev_fire: bool,
    prev_torpedo: bool,

    // Vector beam, phosphor persistence, final RGBA8 framebuffer, GPU accelerator, and audio
    models: CachedModels,
    beam_rgb: Vec<u8>,
    phosphor_rgb: Vec<u8>,
    pub framebuffer: Vec<u8>,
    pub gpu: GpuAccelerator,
    pub audio: StarWarsAudio,
    pub last_audio_samples: Vec<f32>,
}

impl StarWarsGame {
    pub fn new(free_play: bool) -> Self {
        let byte_len = WIDTH * HEIGHT * 4;
        let high_scores = vec![
            HighScoreEntry { initials: ['L', 'U', 'K'], score: 95_000, wave: 4 },
            HighScoreEntry { initials: ['H', 'A', 'N'], score: 72_500, wave: 3 },
            HighScoreEntry { initials: ['L', 'E', 'I'], score: 58_000, wave: 3 },
            HighScoreEntry { initials: ['W', 'E', 'D'], score: 44_000, wave: 2 },
            HighScoreEntry { initials: ['B', 'I', 'G'], score: 31_500, wave: 1 },
        ];
        let mut game = Self {
            state: GameState::Attract,
            phase: MissionPhase::SpaceDogfight,
            free_play,
            credits: 0,
            num_players: 1,
            active_player: 0,
            player_scores: [0, 0],
            player_waves: [1, 1],
            player_shields: [STARTING_SHIELDS, STARTING_SHIELDS],
            score: 0,
            high_score: 95_000,
            wave: 1,
            shields: STARTING_SHIELDS,
            high_scores,
            cross_x: CENTER_X,
            cross_y: CENTER_Y,
            ship_x: 0.0,
            ship_y: 0.0,
            cam_yaw: 0.0,
            cam_pitch: 0.0,
            wave_select_idx: 0,
            state_timer: 0,
            phase_timer: 0,
            banner_text: String::new(),
            banner_timer: 0,
            shield_flash_timer: 0,
            invuln_timer: 0,
            hs_initials: ['R', 'E', 'D'],
            hs_cursor: 0,
            ties: Vec::new(),
            ties_destroyed: 0,
            tie_quota: 6,
            fireballs: Vec::new(),
            lasers: Vec::new(),
            laser_cooldown: 0,
            torpedoes: Vec::new(),
            torpedo_cooldown: 0,
            surface_objs: Vec::new(),
            towers_total: 0,
            towers_cleared: 0,
            surface_scroll: 0.0,
            trench_catwalks: Vec::new(),
            trench_turrets: Vec::new(),
            trench_scroll: 0.0,
            exhaust_port_z: 1800.0,
            fired_lasers_in_trench: false,
            debris: Vec::new(),
            stars: Vec::with_capacity(90),
            rng_state: 0x5741_5253,
            frame_count: 0,
            prev_coin1: false,
            prev_coin2: false,
            prev_start1: false,
            prev_start2: false,
            prev_left: false,
            prev_right: false,
            prev_up: false,
            prev_down: false,
            prev_fire: false,
            prev_torpedo: false,
            models: CachedModels::new(),
            beam_rgb: vec![0; byte_len],
            phosphor_rgb: vec![0; byte_len],
            framebuffer: vec![0; byte_len],
            gpu: GpuAccelerator::new(WIDTH, HEIGHT),
            audio: StarWarsAudio::new(),
            last_audio_samples: Vec::new(),
        };
        game.init_stars();
        game.spawn_attract_demo_ties();
        game.render_and_offload();
        game
    }

    pub fn toggle_free_play(&mut self) -> bool {
        self.free_play = !self.free_play;
        self.free_play
    }

    #[inline]
    fn rand_u32(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = if x == 0 { 0xA5A5_5A5A } else { x };
        self.rng_state
    }

    #[inline]
    fn rand_f32(&mut self) -> f32 {
        (self.rand_u32() & 0x00FF_FFFF) as f32 / 16_777_216.0
    }

    #[inline]
    fn rand_signed(&mut self) -> f32 {
        self.rand_f32() * 2.0 - 1.0
    }

    fn init_stars(&mut self) {
        self.stars.clear();
        let palette = [COL_WHITE, COL_SILVER, COL_CYAN, COL_YELLOW];
        for i in 0..84 {
            let x = self.rand_signed() * 520.0;
            let y = self.rand_signed() * 420.0;
            let z = 30.0 + self.rand_f32() * 820.0;
            self.stars.push(Star3D {
                x,
                y,
                z,
                color: palette[i % palette.len()],
            });
        }
    }

    fn spawn_attract_demo_ties(&mut self) {
        self.ties.clear();
        self.fireballs.clear();
        self.lasers.clear();
        for i in 0..3 {
            let is_vader = i == 2;
            self.ties.push(TieShip {
                is_vader,
                x: (i as f32 - 1.0) * 95.0,
                y: (i as f32 - 1.0) * 28.0,
                z: 220.0 + i as f32 * 95.0,
                vx: 1.1,
                vy: 0.45,
                vz: -1.4,
                roll: 0.0,
                yaw: 0.0,
                hp: if is_vader { 3 } else { 1 },
                fire_cooldown: 55 + (i as u16) * 35,
                phase_seed: i as f32 * 1.9,
            });
        }
    }

    fn add_score(&mut self, pts: u32) {
        self.score = self.score.saturating_add(pts);
        self.player_scores[self.active_player] = self.score;
        if self.score > self.high_score {
            self.high_score = self.score;
        }
    }

    fn set_banner(&mut self, msg: impl Into<String>, frames: u16) {
        self.banner_text = msg.into();
        self.banner_timer = frames;
    }

    /// Starts active gameplay on `wave` (`1..`), initializing Phase 1 Space Dogfight.
    pub fn start_playing_wave(&mut self, wave: u32) {
        self.state = GameState::Playing;
        self.wave = wave.max(1);
        self.player_waves[self.active_player] = self.wave;
        self.enter_space_dogfight();
        self.audio.play_main_fanfare();
    }

    pub fn enter_space_dogfight(&mut self) {
        self.phase = MissionPhase::SpaceDogfight;
        self.phase_timer = 0;
        self.cross_x = CENTER_X;
        self.cross_y = CENTER_Y;
        self.ship_x = 0.0;
        self.ship_y = 0.0;
        self.ties.clear();
        self.fireballs.clear();
        self.lasers.clear();
        self.torpedoes.clear();
        self.ties_destroyed = 0;
        self.tie_quota = 5 + self.wave * 2;

        let initial_ties = (3 + (self.wave as usize).min(3)).min(5);
        for i in 0..initial_ties {
            self.spawn_tie_fighter(i == 0 && self.wave >= 1);
        }
        self.set_banner(format!("RED FIVE STANDING BY - WAVE {}", self.wave), 120);
    }

    fn spawn_tie_fighter(&mut self, is_vader: bool) {
        let x = self.rand_signed() * 195.0;
        let y = self.rand_signed() * 125.0;
        let z = 440.0 + self.rand_f32() * 240.0;
        let speed_scale = 1.0 + (self.wave.saturating_sub(1) as f32) * 0.14;
        let seed = self.rand_f32() * TAU;
        let vx = self.rand_signed() * 1.8 * speed_scale;
        let vy = self.rand_signed() * 1.2 * speed_scale;
        let vz = -(2.1 + self.rand_f32() * 1.2) * speed_scale;
        let fire_cooldown = 45 + (self.rand_u32() % 55) as u16;
        self.ties.push(TieShip {
            is_vader,
            x,
            y,
            z,
            vx,
            vy,
            vz,
            roll: 0.0,
            yaw: 0.0,
            hp: if is_vader { 3 } else { 1 },
            fire_cooldown,
            phase_seed: seed,
        });
    }

    /// Transitions into Phase 2: Death Star Surface low-altitude assault.
    pub fn enter_surface_phase(&mut self) {
        self.phase = MissionPhase::SurfaceApproach;
        self.phase_timer = 0;
        self.ties.clear();
        self.fireballs.clear();
        self.torpedoes.clear();
        self.surface_objs.clear();
        self.surface_scroll = 0.0;
        self.ship_x = 0.0;
        self.ship_y = 26.0;

        let tower_count = (6 + self.wave * 2).min(14);
        self.towers_total = tower_count;
        self.towers_cleared = 0;

        for i in 0..tower_count {
            let z = 240.0 + (i as f32) * 140.0;
            let lane_x = ((i as i32 % 5) - 2) as f32 * 58.0 + self.rand_signed() * 18.0;
            self.surface_objs.push(SurfaceObject {
                kind: SurfaceKind::LaserTower,
                x: lane_x,
                z,
                top_alive: true,
                fire_cooldown: 50 + ((i * 23) % 60) as u16,
            });

            // Accompanying armored bunker offset horizontally
            let bx = if lane_x >= 0.0 {
                lane_x - 86.0
            } else {
                lane_x + 86.0
            };
            self.surface_objs.push(SurfaceObject {
                kind: SurfaceKind::Bunker,
                x: bx,
                z: z + 65.0,
                top_alive: true,
                fire_cooldown: 65 + ((i * 31) % 55) as u16,
            });
        }

        self.audio.play_r2d2_chirp();
        self.set_banner("ATTACK DEATH STAR SURFACE TOWERS", 115);
    }

    /// Transitions into Phase 3: Equatorial Death Star Trench Run toward the Exhaust Port.
    pub fn enter_trench_phase(&mut self) {
        self.phase = MissionPhase::TrenchRun;
        self.phase_timer = 0;
        self.ties.clear();
        self.fireballs.clear();
        self.torpedoes.clear();
        self.surface_objs.clear();
        self.trench_catwalks.clear();
        self.trench_turrets.clear();
        self.trench_scroll = 0.0;
        self.ship_x = 0.0;
        self.ship_y = 0.0;
        self.fired_lasers_in_trench = false;

        let num_catwalks = (5 + self.wave as usize).min(10);
        for i in 0..num_catwalks {
            let z = 320.0 + (i as f32) * 195.0;
            // Alternate upper, lower, left, and right catwalk girders so there is always a clear flight gap
            let (x0, x1, y0, y1, col) = match (i + self.wave as usize) % 4 {
                0 => (-TRENCH_HALF_W, TRENCH_HALF_W, 12.0, TRENCH_CEIL_Y - 4.0, COL_RED),
                1 => (-TRENCH_HALF_W, TRENCH_HALF_W, TRENCH_FLOOR_Y + 4.0, -10.0, COL_ORANGE),
                2 => (-TRENCH_HALF_W, 24.0, -56.0, 62.0, COL_MAGENTA),
                _ => (-24.0, TRENCH_HALF_W, -56.0, 62.0, COL_RED),
            };
            let edges = build_catwalk_beam_edges(x0, x1, y0, y1, 8.0, col);
            self.trench_catwalks.push(CatwalkBarrier {
                z,
                x0,
                x1,
                y0,
                y1,
                edges,
            });

            // Trench floor gun turrets between catwalks
            let tx = if i % 2 == 0 { -66.0 } else { 66.0 };
            self.trench_turrets.push(TrenchTurret {
                x: tx,
                y: TRENCH_FLOOR_Y,
                z: z - 85.0,
                alive: true,
                fire_cooldown: 48 + ((i * 29) % 50) as u16,
            });
        }

        self.exhaust_port_z = 320.0 + (num_catwalks as f32) * 195.0 + 210.0;
        self.audio.play_force_motif();
        self.set_banner(STR_USE_THE_FORCE, 130);
    }

    fn trigger_death_star_explosion(&mut self, used_the_force: bool) {
        self.phase = MissionPhase::DeathStarExplosion;
        self.phase_timer = 0;
        self.ties.clear();
        self.fireballs.clear();
        self.lasers.clear();
        self.torpedoes.clear();
        self.trench_catwalks.clear();
        self.trench_turrets.clear();

        let base_bonus = 25_000 * self.wave;
        let force_bonus = if used_the_force { 5_000 * self.wave } else { 0 };
        self.add_score(base_bonus + force_bonus);

        if self.shields < MAX_SHIELDS {
            self.shields += 1;
            self.player_shields[self.active_player] = self.shields;
        }

        // Spawn 110 high-velocity RGB 3D vector shards from the detonating Death Star core
        self.debris.clear();
        let cols = [COL_WHITE, COL_YELLOW, COL_ORANGE, COL_RED, COL_CYAN, COL_GREEN];
        for i in 0..110 {
            let theta = self.rand_f32() * TAU;
            let z_u = self.rand_signed();
            let r_xy = (1.0 - z_u * z_u).max(0.0).sqrt();
            let dir = [r_xy * theta.cos(), r_xy * theta.sin(), z_u];
            let spd = 2.4 + self.rand_f32() * 6.8;
            let len = 10.0 + self.rand_f32() * 22.0;
            self.debris.push(VectorDebris {
                pos: [dir[0] * 18.0, dir[1] * 18.0, 340.0 + dir[2] * 18.0],
                vel: [dir[0] * spd, dir[1] * spd, dir[2] * spd * 0.6],
                dir,
                len,
                color: cols[i % cols.len()],
                ttl: 155,
                max_ttl: 155,
            });
        }

        self.audio.play_death_star_explosion();
        if used_the_force {
            self.set_banner(
                format!("GREAT SHOT KID! FORCE BONUS +{}", base_bonus + force_bonus),
                170,
            );
        } else {
            self.set_banner(format!("DEATH STAR DESTROYED! +{}", base_bonus), 170);
        }
    }

    fn spawn_explosion_burst(&mut self, pos: [f32; 3], color: [u8; 3], count: usize, big: bool) {
        for i in 0..count {
            let a = (i as f32 / count.max(1) as f32) * TAU + self.rand_f32() * 0.4;
            let vz = self.rand_signed() * 2.2;
            let spd = if big { 2.8 } else { 1.8 } + self.rand_f32() * 2.6;
            let dir = [a.cos(), a.sin(), self.rand_signed() * 0.5];
            let c = if i % 3 == 0 {
                COL_WHITE
            } else if i % 2 == 0 {
                COL_YELLOW
            } else {
                color
            };
            self.debris.push(VectorDebris {
                pos,
                vel: [dir[0] * spd, dir[1] * spd, vz],
                dir,
                len: if big { 13.0 } else { 7.5 },
                color: c,
                ttl: if big { 38 } else { 22 },
                max_ttl: if big { 38 } else { 22 },
            });
        }
    }

    fn apply_shield_damage(&mut self) {
        if self.invuln_timer > 0 || self.state != GameState::Playing {
            return;
        }
        self.shields -= 1;
        self.player_shields[self.active_player] = self.shields;
        self.shield_flash_timer = 18;
        self.invuln_timer = 42;
        self.audio.play_shield_hit();

        if self.shields <= 0 {
            self.shields = 0;
            self.player_shields[self.active_player] = 0;
            self.handle_pilot_down();
        } else if self.shields <= 2 {
            self.set_banner("WARNING - DEFLECTOR SHIELDS LOW!", 75);
        }
    }

    fn handle_pilot_down(&mut self) {
        // If 2-player alternating and other pilot still has shields, switch active pilot
        if self.num_players == 2 {
            let other = 1 - self.active_player;
            if self.player_shields[other] > 0 {
                self.active_player = other;
                self.score = self.player_scores[other];
                self.wave = self.player_waves[other];
                self.shields = self.player_shields[other];
                self.start_playing_wave(self.wave);
                self.set_banner(format!("PLAYER {} READY", other + 1), 110);
                return;
            }
        }

        // Check if player qualifies for Top 5 Rebel Pilots leaderboard
        let qualifies = self.score > 0
            && (self.high_scores.len() < 5
                || self.score > self.high_scores.last().map(|e| e.score).unwrap_or(0));
        if qualifies {
            self.state = GameState::HighScoreEntry;
            self.state_timer = 0;
            self.hs_initials = ['R', 'E', 'D'];
            self.hs_cursor = 0;
        } else {
            self.state = GameState::GameOver;
            self.state_timer = 0;
        }
    }

    fn begin_new_session(&mut self, players: usize) {
        self.num_players = players.clamp(1, 2);
        self.active_player = 0;
        self.player_scores = [0, 0];
        self.player_waves = [1, 1];
        self.player_shields = [
            STARTING_SHIELDS,
            if self.num_players == 2 { STARTING_SHIELDS } else { 0 },
        ];
        self.score = 0;
        self.wave = 1;
        self.shields = STARTING_SHIELDS;
        self.wave_select_idx = 0;
        self.state = GameState::WaveSelect;
        self.state_timer = 0;
        self.audio.play_r2d2_chirp();
    }

    /// Steps one 60 Hz simulation & GPU/CPU vector rendering frame.
    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin_edge = (inputs.coin1 && !self.prev_coin1) || (inputs.coin2 && !self.prev_coin2);
        let start1_edge = inputs.start1 && !self.prev_start1;
        let start2_edge = inputs.start2 && !self.prev_start2;
        let left_edge = inputs.left && !self.prev_left;
        let right_edge = inputs.right && !self.prev_right;
        let up_edge = inputs.up && !self.prev_up;
        let down_edge = inputs.down && !self.prev_down;
        let fire_edge = inputs.fire && !self.prev_fire;
        let torpedo_edge = inputs.torpedo && !self.prev_torpedo;

        self.prev_coin1 = inputs.coin1;
        self.prev_coin2 = inputs.coin2;
        self.prev_start1 = inputs.start1;
        self.prev_start2 = inputs.start2;
        self.prev_left = inputs.left;
        self.prev_right = inputs.right;
        self.prev_up = inputs.up;
        self.prev_down = inputs.down;
        self.prev_fire = inputs.fire;
        self.prev_torpedo = inputs.torpedo;

        if coin_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.audio.play_coin();
        }

        if self.banner_timer > 0 {
            self.banner_timer -= 1;
        }
        if self.shield_flash_timer > 0 {
            self.shield_flash_timer -= 1;
        }
        if self.invuln_timer > 0 {
            self.invuln_timer -= 1;
        }
        if self.laser_cooldown > 0 {
            self.laser_cooldown -= 1;
        }
        if self.torpedo_cooldown > 0 {
            self.torpedo_cooldown -= 1;
        }

        self.step_stars();
        self.step_debris();

        match self.state {
            GameState::Attract => {
                self.state_timer += 1;
                self.step_attract_demo();

                if start2_edge && (self.free_play || self.credits >= 2) {
                    if !self.free_play {
                        self.credits -= 2;
                    }
                    self.begin_new_session(2);
                } else if start1_edge && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.begin_new_session(1);
                }
            }
            GameState::WaveSelect => {
                self.state_timer += 1;
                if left_edge && self.wave_select_idx > 0 {
                    self.wave_select_idx -= 1;
                    self.audio.play_trench_lock_beep();
                } else if right_edge && self.wave_select_idx < 2 {
                    self.wave_select_idx += 1;
                    self.audio.play_trench_lock_beep();
                }

                if fire_edge || torpedo_edge || start1_edge || start2_edge || self.state_timer >= 240
                {
                    let (chosen_wave, skip_bonus) = match self.wave_select_idx {
                        0 => (1, 0),
                        1 => (3, 15_000),
                        _ => (5, 35_000),
                    };
                    if skip_bonus > 0 {
                        self.add_score(skip_bonus);
                    }
                    self.start_playing_wave(chosen_wave);
                }
            }
            GameState::Playing => {
                self.update_flight_yoke(&inputs);
                self.handle_weapons(&inputs, fire_edge, torpedo_edge);
                self.step_lasers_and_torpedoes();
                self.step_fireballs();

                match self.phase {
                    MissionPhase::SpaceDogfight => self.step_space_dogfight(),
                    MissionPhase::SurfaceApproach => self.step_surface_phase(),
                    MissionPhase::TrenchRun => self.step_trench_phase(),
                    MissionPhase::DeathStarExplosion => self.step_death_star_explosion(),
                }
            }
            GameState::HighScoreEntry => {
                self.state_timer += 1;
                let cur = &mut self.hs_initials[self.hs_cursor];
                if up_edge || left_edge {
                    *cur = match *cur {
                        'A' => 'Z',
                        'B'..='Z' => ((*cur as u8) - 1) as char,
                        _ => 'A',
                    };
                } else if down_edge || right_edge {
                    *cur = match *cur {
                        'Z' => 'A',
                        'A'..='Y' => ((*cur as u8) + 1) as char,
                        _ => 'A',
                    };
                }
                if fire_edge || torpedo_edge || start1_edge || self.state_timer >= 600 {
                    if self.hs_cursor < 2 && self.state_timer < 600 {
                        self.hs_cursor += 1;
                        self.audio.play_trench_lock_beep();
                    } else {
                        self.high_scores.push(HighScoreEntry {
                            initials: self.hs_initials,
                            score: self.score,
                            wave: self.wave,
                        });
                        self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
                        self.high_scores.truncate(5);
                        self.state = GameState::GameOver;
                        self.state_timer = 0;
                    }
                }
            }
            GameState::GameOver => {
                self.state_timer += 1;
                if self.state_timer >= 180 || start1_edge || fire_edge {
                    self.state = GameState::Attract;
                    self.state_timer = 0;
                    self.spawn_attract_demo_ties();
                }
            }
        }

        self.render_and_offload();
        self.last_audio_samples = self.audio.generate_frame();
    }

    fn update_flight_yoke(&mut self, inputs: &GameInputs) {
        if let Some((nx, ny)) = inputs.pointer_norm {
            self.cross_x = (72.0 + nx.clamp(0.0, 1.0) * (WIDTH as f32 - 144.0)).clamp(72.0, 696.0);
            self.cross_y =
                (84.0 + ny.clamp(0.0, 1.0) * (HEIGHT as f32 - 140.0)).clamp(84.0, 588.0);
        } else {
            let mut dx = inputs.aim_dx;
            let mut dy = inputs.aim_dy;
            if dx.abs() < 0.01 {
                if inputs.left {
                    dx = -1.0;
                } else if inputs.right {
                    dx = 1.0;
                }
            }
            if dy.abs() < 0.01 {
                if inputs.up {
                    dy = 1.0;
                } else if inputs.down {
                    dy = -1.0;
                }
            }
            let yoke_speed = 9.2;
            self.cross_x = (self.cross_x + dx * yoke_speed).clamp(72.0, 696.0);
            self.cross_y = (self.cross_y - dy * yoke_speed).clamp(84.0, 588.0);
        }

        let norm_x = (self.cross_x - CENTER_X) / (CENTER_X - 72.0);
        let norm_y = (CENTER_Y - self.cross_y) / (CENTER_Y - 84.0);

        // Smoothly steer X-Wing attitude & lateral/vertical position inside Surface / Trench
        self.cam_yaw += (norm_x * 0.22 - self.cam_yaw) * 0.16;
        self.cam_pitch += (norm_y * 0.16 - self.cam_pitch) * 0.16;

        match self.phase {
            MissionPhase::SurfaceApproach => {
                let target_sx = norm_x * 165.0;
                let target_sy = 24.0 + norm_y * 18.0;
                self.ship_x += (target_sx - self.ship_x) * 0.12;
                self.ship_y += (target_sy - self.ship_y) * 0.12;
            }
            MissionPhase::TrenchRun => {
                let target_sx = norm_x * (TRENCH_HALF_W - 22.0);
                let target_sy = norm_y * 62.0;
                self.ship_x += (target_sx - self.ship_x) * 0.15;
                self.ship_y += (target_sy - self.ship_y) * 0.15;
            }
            _ => {
                self.ship_x *= 0.9;
                self.ship_y *= 0.9;
            }
        }
    }

    fn handle_weapons(&mut self, inputs: &GameInputs, fire_edge: bool, torpedo_edge: bool) {
        if self.phase == MissionPhase::DeathStarExplosion {
            return;
        }

        // In the Trench, when the Exhaust Port is within lock range, either dedicated Torpedo
        // or the primary Yoke Trigger launches a Proton Torpedo!
        let in_port_lock =
            self.phase == MissionPhase::TrenchRun && self.exhaust_port_z <= 390.0;

        if self.phase == MissionPhase::TrenchRun
            && self.torpedo_cooldown == 0
            && (torpedo_edge || (in_port_lock && (fire_edge || inputs.torpedo)))
        {
            self.launch_proton_torpedo();
            if !inputs.fire || in_port_lock {
                return;
            }
        }

        if (fire_edge || inputs.fire) && self.laser_cooldown == 0 && self.lasers.len() < 6 {
            self.laser_cooldown = 7;
            self.lasers.push(QuadLaserSalvo {
                target_x: self.cross_x,
                target_y: self.cross_y,
                progress: 0.0,
                color_pair: (self.frame_count & 1) as u8,
            });
            if self.phase == MissionPhase::TrenchRun {
                self.fired_lasers_in_trench = true;
            }
            self.audio.play_quad_laser();
        }
    }

    pub fn launch_proton_torpedo(&mut self) {
        self.torpedo_cooldown = 18;
        // Aim torpedo from cockpit along the ray through `(cross_x, cross_y)`
        let ray_x = (self.cross_x - CENTER_X) / FOCAL;
        let ray_y = (CENTER_Y - self.cross_y) / FOCAL;
        let speed = 13.5;
        // Undo camera yaw/pitch offset so torpedo flies directly toward crosshair world point
        let world_dx = ray_x + self.cam_yaw;
        let world_dy = ray_y + self.cam_pitch;
        self.torpedoes.push(ProtonTorpedo {
            x: self.ship_x,
            y: self.ship_y - 4.0,
            z: 14.0,
            vx: world_dx * speed,
            vy: world_dy * speed,
            vz: speed,
            spin: 0.0,
        });
        self.audio.play_torpedo_fire();
    }

    fn step_lasers_and_torpedoes(&mut self) {
        // Advance converging 4-corner quad-lasers; check hits when salvo converges at target
        let mut i = 0;
        while i < self.lasers.len() {
            self.lasers[i].progress += 0.19;
            if self.lasers[i].progress >= 1.0 {
                let tx = self.lasers[i].target_x;
                let ty = self.lasers[i].target_y;
                self.lasers.swap_remove(i);
                self.resolve_laser_convergence_hit(tx, ty);
            } else {
                i += 1;
            }
        }

        // Advance Proton Torpedoes toward Thermal Exhaust Port
        let mut ti = 0;
        while ti < self.torpedoes.len() {
            self.torpedoes[ti].x += self.torpedoes[ti].vx;
            self.torpedoes[ti].y += self.torpedoes[ti].vy;
            self.torpedoes[ti].z += self.torpedoes[ti].vz;
            self.torpedoes[ti].spin += 0.28;

            let torp = self.torpedoes[ti];
            if self.phase == MissionPhase::TrenchRun {
                let port_y = TRENCH_FLOOR_Y + 20.0;
                let dz = (torp.z - self.exhaust_port_z).abs();
                let dx = torp.x.abs();
                let dy = (torp.y - port_y).abs();
                if dz <= 26.0 && dx <= 30.0 && dy <= 30.0 {
                    let used_force = !self.fired_lasers_in_trench;
                    self.trigger_death_star_explosion(used_force);
                    return;
                }
            }

            if torp.z > 900.0
                || torp.x.abs() > TRENCH_HALF_W + 25.0
                || torp.y < TRENCH_FLOOR_Y - 15.0
                || torp.y > TRENCH_CEIL_Y + 35.0
            {
                self.torpedoes.swap_remove(ti);
            } else {
                ti += 1;
            }
        }
    }

    fn resolve_laser_convergence_hit(&mut self, tx: f32, ty: f32) {
        // 1. Incoming enemy Plasma Fireballs (highest priority defense — 33 pts!)
        let mut hit_fb = None;
        for (idx, fb) in self.fireballs.iter().enumerate() {
            if let Some((sx, sy, rz)) = self.project_point([fb.x, fb.y, fb.z]) {
                let hit_r = ((11.0 * FOCAL / rz).clamp(16.0, 56.0)) * 1.15;
                if (sx - tx).hypot(sy - ty) <= hit_r {
                    hit_fb = Some((idx, [fb.x, fb.y, fb.z]));
                    break;
                }
            }
        }
        if let Some((idx, pos)) = hit_fb {
            self.fireballs.swap_remove(idx);
            self.add_score(33);
            self.spawn_explosion_burst(pos, COL_YELLOW, 10, false);
            self.audio.play_explosion(false);
            return;
        }

        // 2. Imperial TIE Fighters & Darth Vader's TIE Advanced
        let mut best_tie: Option<(usize, f32)> = None;
        for (idx, tie) in self.ties.iter().enumerate() {
            if let Some((sx, sy, rz)) = self.project_point([tie.x, tie.y, tie.z]) {
                let hit_r = (26.0 * FOCAL / rz).clamp(20.0, 84.0);
                let dist = (sx - tx).hypot(sy - ty);
                if dist <= hit_r && best_tie.map_or(true, |(_, bz)| rz < bz) {
                    best_tie = Some((idx, rz));
                }
            }
        }
        if let Some((idx, _)) = best_tie {
            self.ties[idx].hp -= 1;
            let pos = [self.ties[idx].x, self.ties[idx].y, self.ties[idx].z];
            let is_vader = self.ties[idx].is_vader;
            if self.ties[idx].hp <= 0 {
                self.ties.swap_remove(idx);
                let pts = if is_vader { 2_000 } else { 1_000 };
                self.add_score(pts);
                self.ties_destroyed += 1;
                self.spawn_explosion_burst(
                    pos,
                    if is_vader { COL_MAGENTA } else { COL_CYAN },
                    22,
                    true,
                );
                self.audio.play_explosion(true);
            } else {
                // Vader armored hull spark + evasive jink!
                self.ties[idx].vx = -self.ties[idx].vx * 1.25;
                self.ties[idx].z = (self.ties[idx].z + 55.0).min(580.0);
                self.add_score(250);
                self.spawn_explosion_burst(pos, COL_MAGENTA, 10, false);
                self.audio.play_explosion(false);
            }
            return;
        }

        // 3. Death Star Surface Laser Tower Tops (200 pts) & Armored Bunkers (100 pts)
        if self.phase == MissionPhase::SurfaceApproach {
            let mut hit_surf: Option<usize> = None;
            for (idx, obj) in self.surface_objs.iter().enumerate() {
                if !obj.top_alive {
                    continue;
                }
                let target_y = match obj.kind {
                    SurfaceKind::LaserTower => 50.0,
                    SurfaceKind::Bunker => 7.0,
                };
                if let Some((sx, sy, rz)) = self.project_point([obj.x, target_y, obj.z]) {
                    let hit_r = (17.0 * FOCAL / rz).clamp(18.0, 68.0);
                    if (sx - tx).hypot(sy - ty) <= hit_r {
                        hit_surf = Some(idx);
                        break;
                    }
                }
            }
            if let Some(idx) = hit_surf {
                self.surface_objs[idx].top_alive = false;
                let kind = self.surface_objs[idx].kind;
                let pos = [
                    self.surface_objs[idx].x,
                    if kind == SurfaceKind::LaserTower { 50.0 } else { 8.0 },
                    self.surface_objs[idx].z,
                ];
                match kind {
                    SurfaceKind::LaserTower => {
                        self.add_score(200);
                        self.towers_cleared += 1;
                        self.spawn_explosion_burst(pos, COL_YELLOW, 16, true);
                        self.audio.play_explosion(true);
                        if self.towers_cleared == self.towers_total && self.towers_total > 0 {
                            let bonus = 2_000 * self.wave;
                            self.add_score(bonus);
                            self.set_banner(format!("ALL TOWERS CLEARED! +{}", bonus), 95);
                            self.audio.play_r2d2_chirp();
                        }
                    }
                    SurfaceKind::Bunker => {
                        self.add_score(100);
                        self.spawn_explosion_burst(pos, COL_ORANGE, 12, false);
                        self.audio.play_explosion(false);
                    }
                }
                return;
            }
        }

        // 4. Trench Gun Turrets (100 pts)
        if self.phase == MissionPhase::TrenchRun {
            let mut hit_turret: Option<usize> = None;
            for (idx, tur) in self.trench_turrets.iter().enumerate() {
                if !tur.alive {
                    continue;
                }
                if let Some((sx, sy, rz)) = self.project_point([tur.x, tur.y + 6.0, tur.z]) {
                    let hit_r = (15.0 * FOCAL / rz).clamp(18.0, 62.0);
                    if (sx - tx).hypot(sy - ty) <= hit_r {
                        hit_turret = Some(idx);
                        break;
                    }
                }
            }
            if let Some(idx) = hit_turret {
                self.trench_turrets[idx].alive = false;
                let pos = [
                    self.trench_turrets[idx].x,
                    self.trench_turrets[idx].y + 6.0,
                    self.trench_turrets[idx].z,
                ];
                self.add_score(100);
                self.spawn_explosion_burst(pos, COL_ORANGE, 14, false);
                self.audio.play_explosion(false);
            }
        }
    }

    fn spawn_enemy_fireball(&mut self, from: [f32; 3]) {
        if self.fireballs.len() >= 8 {
            return;
        }
        let dx = self.ship_x - from[0];
        let dy = self.ship_y - from[1];
        let dz = 12.0 - from[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0);
        let spd = 4.3 + (self.wave.saturating_sub(1) as f32) * 0.35;
        self.fireballs.push(Fireball {
            x: from[0],
            y: from[1],
            z: from[2],
            vx: (dx / dist) * spd,
            vy: (dy / dist) * spd,
            vz: (dz / dist) * spd,
            spin: 0.0,
        });
        self.audio.play_fireball_shot();
    }

    fn step_fireballs(&mut self) {
        let mut i = 0;
        while i < self.fireballs.len() {
            self.fireballs[i].x += self.fireballs[i].vx;
            self.fireballs[i].y += self.fireballs[i].vy;
            self.fireballs[i].z += self.fireballs[i].vz;
            self.fireballs[i].spin += 0.22;

            let fb = &self.fireballs[i];
            if fb.z <= 16.0 {
                let hit =
                    (fb.x - self.ship_x).abs() <= 42.0 && (fb.y - self.ship_y).abs() <= 42.0;
                self.fireballs.swap_remove(i);
                if hit {
                    self.apply_shield_damage();
                }
            } else {
                i += 1;
            }
        }
    }

    fn step_space_dogfight(&mut self) {
        self.phase_timer += 1;

        let desired_active = (3 + (self.wave as usize).min(3)).min(5);
        if self.ties.len() < desired_active && self.ties_destroyed < self.tie_quota {
            let has_vader = self.ties.iter().any(|t| t.is_vader);
            let spawn_vader = !has_vader && (self.phase_timer % 180 == 0);
            self.spawn_tie_fighter(spawn_vader);
            if self.phase_timer % 90 == 0 {
                self.audio.play_tie_scream();
            }
        }

        let mut pending_shots: Vec<[f32; 3]> = Vec::new();
        let t_sec = self.frame_count as f32 / 60.0;
        for tie in &mut self.ties {
            tie.x += tie.vx + (t_sec * 1.9 + tie.phase_seed).cos() * 1.35;
            tie.y += tie.vy + (t_sec * 2.3 + tie.phase_seed).sin() * 1.05;
            tie.z += tie.vz;
            tie.roll = (t_sec * 2.0 + tie.phase_seed).sin() * 0.36;
            tie.yaw = (tie.vx * 0.14).clamp(-0.45, 0.45);

            if tie.x.abs() > 240.0 {
                tie.vx = -tie.vx;
                tie.x = tie.x.clamp(-240.0, 240.0);
            }
            if tie.y.abs() > 155.0 {
                tie.vy = -tie.vy;
                tie.y = tie.y.clamp(-155.0, 155.0);
            }

            if tie.fire_cooldown > 0 {
                tie.fire_cooldown -= 1;
            } else if tie.z > 95.0 && tie.z < 460.0 {
                pending_shots.push([tie.x, tie.y - 3.0, tie.z - 8.0]);
                tie.fire_cooldown = if tie.is_vader { 52 } else { 78 };
            }

            // Flyby past cockpit loops back into attack formation
            if tie.z < 28.0 {
                tie.z = 540.0;
            }
        }

        for origin in pending_shots {
            self.spawn_enemy_fireball(origin);
        }

        if self.ties_destroyed >= self.tie_quota || self.phase_timer >= 960 {
            self.enter_surface_phase();
        }
    }

    fn step_surface_phase(&mut self) {
        self.phase_timer += 1;
        let forward_spd = 4.8 + (self.wave.saturating_sub(1) as f32) * 0.45;
        self.surface_scroll = (self.surface_scroll + forward_spd) % 80.0;

        let mut pending_shots = Vec::new();
        let mut hit_tower = false;
        let mut i = 0;
        while i < self.surface_objs.len() {
            self.surface_objs[i].z -= forward_spd;
            let obj = &mut self.surface_objs[i];
            if obj.top_alive {
                if obj.fire_cooldown > 0 {
                    obj.fire_cooldown -= 1;
                } else if obj.z > 110.0 && obj.z < 520.0 {
                    let sy = if obj.kind == SurfaceKind::LaserTower {
                        52.0
                    } else {
                        10.0
                    };
                    pending_shots.push([obj.x, sy, obj.z]);
                    obj.fire_cooldown = 85;
                }
            }

            if obj.z <= 20.0 {
                // Intact Laser Tower collides if pilot flies directly into its column
                if obj.kind == SurfaceKind::LaserTower
                    && obj.top_alive
                    && (obj.x - self.ship_x).abs() < 19.0
                    && self.ship_y < 54.0
                {
                    hit_tower = true;
                }
                self.surface_objs.remove(i);
            } else {
                i += 1;
            }
        }

        for origin in pending_shots {
            self.spawn_enemy_fireball(origin);
        }
        if hit_tower {
            self.apply_shield_damage();
        }

        if self.surface_objs.is_empty() && self.state == GameState::Playing {
            self.enter_trench_phase();
        }
    }

    fn step_trench_phase(&mut self) {
        self.phase_timer += 1;
        let forward_spd = 5.4 + (self.wave.saturating_sub(1) as f32) * 0.48;
        self.trench_scroll = (self.trench_scroll + forward_spd) % 90.0;
        self.exhaust_port_z -= forward_spd;

        if self.exhaust_port_z <= 360.0 && self.exhaust_port_z > 55.0 && self.phase_timer % 16 == 0 {
            self.audio.play_trench_lock_beep();
        }

        // Advance catwalk barriers & check 3D box collision with X-Wing hull
        let mut hit_catwalk = false;
        let mut ci = 0;
        while ci < self.trench_catwalks.len() {
            self.trench_catwalks[ci].z -= forward_spd;
            let cw = &self.trench_catwalks[ci];
            if cw.z <= 18.0 {
                if self.ship_x >= cw.x0 - 8.0
                    && self.ship_x <= cw.x1 + 8.0
                    && self.ship_y >= cw.y0 - 8.0
                    && self.ship_y <= cw.y1 + 8.0
                {
                    hit_catwalk = true;
                }
                self.trench_catwalks.remove(ci);
            } else {
                ci += 1;
            }
        }

        // Advance trench gun turrets
        let mut pending_shots = Vec::new();
        let mut ti = 0;
        while ti < self.trench_turrets.len() {
            self.trench_turrets[ti].z -= forward_spd;
            let tur = &mut self.trench_turrets[ti];
            if tur.alive {
                if tur.fire_cooldown > 0 {
                    tur.fire_cooldown -= 1;
                } else if tur.z > 120.0 && tur.z < 520.0 {
                    pending_shots.push([tur.x, tur.y + 10.0, tur.z]);
                    tur.fire_cooldown = 78;
                }
            }
            if tur.z <= 16.0 {
                self.trench_turrets.remove(ti);
            } else {
                ti += 1;
            }
        }

        for origin in pending_shots {
            self.spawn_enemy_fireball(origin);
        }
        if hit_catwalk {
            self.apply_shield_damage();
            if self.state != GameState::Playing {
                return;
            }
        }

        // If the pilot overshoots the Exhaust Port without destroying it, pull up and retry Trench Run
        if self.exhaust_port_z <= 28.0 {
            self.apply_shield_damage();
            if self.state == GameState::Playing {
                self.enter_trench_phase();
                self.set_banner("MISSED EXHAUST PORT - PULL UP FOR SECOND PASS!", 110);
            }
        }
    }

    fn step_death_star_explosion(&mut self) {
        self.phase_timer += 1;
        if self.phase_timer >= 175 {
            self.wave += 1;
            self.player_waves[self.active_player] = self.wave;
            self.start_playing_wave(self.wave);
        }
    }

    fn step_attract_demo(&mut self) {
        let t = self.frame_count as f32 / 60.0;
        self.cross_x = CENTER_X + (t * 1.3).sin() * 145.0;
        self.cross_y = CENTER_Y + (t * 1.7).cos() * 82.0;
        self.cam_yaw = (t * 0.6).sin() * 0.08;
        self.cam_pitch = (t * 0.5).cos() * 0.05;

        for tie in &mut self.ties {
            tie.x += (t * 1.6 + tie.phase_seed).cos() * 1.8;
            tie.y += (t * 2.1 + tie.phase_seed).sin() * 1.1;
            tie.z += tie.vz;
            tie.roll = (t * 1.9 + tie.phase_seed).sin() * 0.35;
            if tie.z < 55.0 {
                tie.z = 510.0;
            }
        }

        // Every ~11 seconds in Attract mode, fire a silent visual demo quad-laser salvo
        if (self.state_timer % 520) > 300 && self.state_timer % 26 == 0 && self.lasers.len() < 3 {
            self.lasers.push(QuadLaserSalvo {
                target_x: self.cross_x,
                target_y: self.cross_y,
                progress: 0.0,
                color_pair: (self.frame_count & 1) as u8,
            });
        }
        let mut i = 0;
        while i < self.lasers.len() {
            self.lasers[i].progress += 0.16;
            if self.lasers[i].progress >= 1.0 {
                self.lasers.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn step_stars(&mut self) {
        let warp = match (self.state, self.phase) {
            (GameState::Playing, MissionPhase::DeathStarExplosion) => 9.5,
            (GameState::Playing, _) => 4.2,
            _ => 2.2,
        };
        for s in &mut self.stars {
            s.z -= warp;
            if s.z <= Z_NEAR + 2.0 {
                s.z = 820.0;
            }
        }
    }

    fn step_debris(&mut self) {
        let mut i = 0;
        while i < self.debris.len() {
            self.debris[i].pos[0] += self.debris[i].vel[0];
            self.debris[i].pos[1] += self.debris[i].vel[1];
            self.debris[i].pos[2] += self.debris[i].vel[2];
            if self.debris[i].ttl <= 1 {
                self.debris.swap_remove(i);
            } else {
                self.debris[i].ttl -= 1;
                i += 1;
            }
        }
    }

    // -------------------------------------------------------------------------
    // 3D Vector Projection & Additive Amplifone RGB Electron-Beam Rasterizer
    // -------------------------------------------------------------------------

    #[inline]
    fn world_to_camera(&self, p: [f32; 3]) -> [f32; 3] {
        let dx = p[0] - self.ship_x;
        let dy = p[1] - self.ship_y;
        let dz = p[2];

        let (sy, cy) = self.cam_yaw.sin_cos();
        let (sp, cp) = self.cam_pitch.sin_cos();

        let rx = dx * cy - dz * sy;
        let rz0 = dx * sy + dz * cy;
        let ry = dy * cp - rz0 * sp;
        let rz = dy * sp + rz0 * cp;
        [rx, ry, rz]
    }

    #[inline]
    fn project_point(&self, world: [f32; 3]) -> Option<(f32, f32, f32)> {
        let [rx, ry, rz] = self.world_to_camera(world);
        if rz < Z_NEAR {
            return None;
        }
        let sx = CENTER_X + (rx / rz) * FOCAL;
        let sy = CENTER_Y - (ry / rz) * FOCAL;
        Some((sx, sy, rz))
    }

    #[inline]
    fn put_beam_px(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x < 0 || x >= WIDTH as i32 || y < 0 || y >= HEIGHT as i32 {
            return;
        }
        let idx = (y as usize * WIDTH + x as usize) * 4;
        self.beam_rgb[idx] = self.beam_rgb[idx].saturating_add(rgb[0]);
        self.beam_rgb[idx + 1] = self.beam_rgb[idx + 1].saturating_add(rgb[1]);
        self.beam_rgb[idx + 2] = self.beam_rgb[idx + 2].saturating_add(rgb[2]);
        self.beam_rgb[idx + 3] = 255;
    }

    /// Draws an anti-aliased glowing RGB vector beam stroke in top-down screen space.
    fn draw_beam_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: [u8; 3], gain: f32) {
        // Trivial reject when completely far outside viewport
        if (x0 < -60.0 && x1 < -60.0)
            || (x0 > WIDTH as f32 + 60.0 && x1 > WIDTH as f32 + 60.0)
            || (y0 < -60.0 && y1 < -60.0)
            || (y0 > HEIGHT as f32 + 60.0 && y1 > HEIGHT as f32 + 60.0)
        {
            return;
        }

        let dx = x1 - x0;
        let dy = y1 - y0;
        let steps = dx.abs().max(dy.abs()).ceil() as i32;
        let g = gain.clamp(0.0, 1.35);
        let core = [
            (color[0] as f32 * g).clamp(0.0, 255.0) as u8,
            (color[1] as f32 * g).clamp(0.0, 255.0) as u8,
            (color[2] as f32 * g).clamp(0.0, 255.0) as u8,
        ];
        if core[0] == 0 && core[1] == 0 && core[2] == 0 {
            return;
        }

        if steps <= 0 {
            self.put_beam_px(x0.round() as i32, y0.round() as i32, core);
            return;
        }

        let clamped_steps = steps.min(1600);
        let inv = 1.0 / clamped_steps as f32;
        let soft = [core[0] / 3, core[1] / 3, core[2] / 3];
        let horiz_major = dx.abs() >= dy.abs();

        for s in 0..=clamped_steps {
            let t = s as f32 * inv;
            let px = (x0 + dx * t).round() as i32;
            let py = (y0 + dy * t).round() as i32;
            self.put_beam_px(px, py, core);
            if horiz_major {
                self.put_beam_px(px, py + 1, soft);
            } else {
                self.put_beam_px(px + 1, py, soft);
            }
        }
    }

    fn draw_3d_segment(&mut self, w0: [f32; 3], w1: [f32; 3], color: [u8; 3], intensity: u8) {
        let mut c0 = self.world_to_camera(w0);
        let mut c1 = self.world_to_camera(w1);

        if c0[2] < Z_NEAR && c1[2] < Z_NEAR {
            return;
        }
        if c0[2] < Z_NEAR {
            let t = (Z_NEAR - c0[2]) / (c1[2] - c0[2]);
            c0[0] += (c1[0] - c0[0]) * t;
            c0[1] += (c1[1] - c0[1]) * t;
            c0[2] = Z_NEAR;
        } else if c1[2] < Z_NEAR {
            let t = (Z_NEAR - c1[2]) / (c0[2] - c1[2]);
            c1[0] += (c0[0] - c1[0]) * t;
            c1[1] += (c0[1] - c1[1]) * t;
            c1[2] = Z_NEAR;
        }

        let sx0 = CENTER_X + (c0[0] / c0[2]) * FOCAL;
        let sy0 = CENTER_Y - (c0[1] / c0[2]) * FOCAL;
        let sx1 = CENTER_X + (c1[0] / c1[2]) * FOCAL;
        let sy1 = CENTER_Y - (c1[1] / c1[2]) * FOCAL;

        let avg_z = 0.5 * (c0[2] + c1[2]);
        let depth_atten = (1.18 - avg_z / 1350.0).clamp(0.32, 1.15);
        let gain = (intensity as f32 / 15.0) * depth_atten;
        self.draw_beam_line(sx0, sy0, sx1, sy1, color, gain);
    }

    fn draw_model_3d(
        &mut self,
        edges: &[Edge3D],
        pos: [f32; 3],
        scale: f32,
        yaw: f32,
        pitch: f32,
        roll: f32,
    ) {
        let (sr, cr) = roll.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sy, cy) = yaw.sin_cos();

        let xform = |p: [f32; 3]| -> [f32; 3] {
            let x0 = p[0] * scale;
            let y0 = p[1] * scale;
            let z0 = p[2] * scale;
            // Roll (XY)
            let x1 = x0 * cr - y0 * sr;
            let y1 = x0 * sr + y0 * cr;
            // Pitch (YZ)
            let y2 = y1 * cp - z0 * sp;
            let z2 = y1 * sp + z0 * cp;
            // Yaw (XZ)
            let x3 = x1 * cy + z2 * sy;
            let z3 = -x1 * sy + z2 * cy;
            [pos[0] + x3, pos[1] + y2, pos[2] + z3]
        };

        for idx in 0..edges.len() {
            let e = edges[idx];
            self.draw_3d_segment(xform(e.a), xform(e.b), e.color, e.intensity);
        }
    }

    fn draw_vector_text(&mut self, x: f32, y_top: f32, text: &str, scale: f32, color: [u8; 3]) {
        let mut cx = x;
        let adv = FONT_CHAR_ADVANCE as f32 * scale;
        for ch in text.chars() {
            for seg in glyph_for_char(ch) {
                let sx0 = cx + seg.x0 as f32 * scale;
                let sy0 = y_top + (12.0 - seg.y0 as f32) * scale;
                let sx1 = cx + seg.x1 as f32 * scale;
                let sy1 = y_top + (12.0 - seg.y1 as f32) * scale;
                self.draw_beam_line(sx0, sy0, sx1, sy1, color, seg.z as f32 / 14.0);
            }
            cx += adv;
        }
    }

    fn draw_vector_text_centered(&mut self, y_top: f32, text: &str, scale: f32, color: [u8; 3]) {
        let char_count = text.chars().count();
        if char_count == 0 {
            return;
        }
        let width = ((char_count as i32 - 1) * FONT_CHAR_ADVANCE as i32 + 8) as f32 * scale;
        let x = (WIDTH as f32 - width) * 0.5;
        self.draw_vector_text(x, y_top, text, scale, color);
    }

    fn render_and_offload(&mut self) {
        self.beam_rgb.fill(0);

        match self.state {
            GameState::Attract => self.render_attract_screen(),
            GameState::WaveSelect => self.render_wave_select_screen(),
            GameState::Playing => self.render_playing_screen(),
            GameState::HighScoreEntry => self.render_high_score_entry_screen(),
            GameState::GameOver => self.render_game_over_screen(),
        }

        // Run 2-pass Amplifone phosphor persistence + 13-tap RGB bloom on GPU (or CPU fallback)
        self.gpu.process_amplifone_frame(
            &self.beam_rgb,
            &mut self.phosphor_rgb,
            &mut self.framebuffer,
            138,
            268,
        );
    }

    fn render_starfield(&mut self) {
        for i in 0..self.stars.len() {
            let s = self.stars[i];
            if let Some((sx, sy, rz)) = self.project_point([s.x, s.y, s.z]) {
                let tail = (10.0 - rz * 0.01).clamp(1.2, 7.0);
                let dx = (sx - CENTER_X) * 0.015 * tail;
                let dy = (sy - CENTER_Y) * 0.015 * tail;
                self.draw_beam_line(sx, sy, sx + dx, sy + dy, s.color, 0.85);
            }
        }
    }

    fn render_hud(&mut self) {
        let p_label = if self.num_players == 2 {
            format!("P{} {:07}", self.active_player + 1, self.score)
        } else {
            format!("SCORE {:07}", self.score)
        };
        self.draw_vector_text(22.0, 14.0, &p_label, 1.55, COL_YELLOW);
        self.draw_vector_text_centered(14.0, &format!("HIGH {:07}", self.high_score), 1.35, COL_CYAN);
        self.draw_vector_text(
            WIDTH as f32 - 156.0,
            14.0,
            &format!("WAVE {:02}", self.wave),
            1.55,
            COL_GREEN,
        );

        // Deflector Shield Icons row
        let shield_col = if self.shields <= 2 && (self.frame_count / 10) % 2 == 0 {
            COL_RED
        } else {
            COL_GREEN
        };
        let count = self.shields.max(0) as usize;
        let start_x = CENTER_X - (count as f32 - 1.0) * 15.0;
        for i in 0..count {
            let cx = start_x + (i as f32) * 30.0;
            let cy = 54.0;
            for seg in SHIELD_ICON_SEGS {
                self.draw_beam_line(
                    cx + seg.x0 as f32 * 1.15,
                    cy - seg.y0 as f32 * 1.15,
                    cx + seg.x1 as f32 * 1.15,
                    cy - seg.y1 as f32 * 1.15,
                    shield_col,
                    1.0,
                );
            }
        }

        // Phase-specific tactical readout
        match self.phase {
            MissionPhase::SpaceDogfight => {
                let rem = self.tie_quota.saturating_sub(self.ties_destroyed);
                self.draw_vector_text(22.0, 44.0, &format!("TIE {:02}", rem), 1.25, COL_CYAN);
            }
            MissionPhase::SurfaceApproach => {
                let rem = self.towers_total.saturating_sub(self.towers_cleared);
                self.draw_vector_text(22.0, 44.0, &format!("TOWERS {:02}", rem), 1.25, COL_ORANGE);
            }
            MissionPhase::TrenchRun => {
                let range = (self.exhaust_port_z.max(0.0) as u32).min(9999);
                let col = if range <= 360 { COL_YELLOW } else { COL_RED };
                self.draw_vector_text(
                    WIDTH as f32 - 196.0,
                    44.0,
                    &format!("RANGE {:04}", range),
                    1.3,
                    col,
                );
                if !self.fired_lasers_in_trench {
                    self.draw_vector_text(22.0, 44.0, STR_USE_THE_FORCE, 1.15, COL_CYAN);
                }
            }
            MissionPhase::DeathStarExplosion => {}
        }

        if self.banner_timer > 0 && !self.banner_text.is_empty() {
            let banner = self.banner_text.clone();
            self.draw_vector_text_centered(82.0, &banner, 1.35, COL_YELLOW);
        }
    }

    fn render_flight_crosshair(&mut self) {
        let cx = self.cross_x;
        let cy = self.cross_y;
        let lock = self.phase == MissionPhase::TrenchRun && self.exhaust_port_z <= 360.0;
        let outer_col = if lock { COL_RED } else { COL_YELLOW };
        let inner_col = if lock { COL_YELLOW } else { COL_GREEN };

        // X-Wing targeting computer corner brackets & central reticle
        let b = 22.0;
        let g = 9.0;
        for &(sx, sy) in &[(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            self.draw_beam_line(
                cx + sx * b,
                cy + sy * b,
                cx + sx * g,
                cy + sy * b,
                outer_col,
                1.0,
            );
            self.draw_beam_line(
                cx + sx * b,
                cy + sy * b,
                cx + sx * b,
                cy + sy * g,
                outer_col,
                1.0,
            );
        }
        // Crosshair ticks
        self.draw_beam_line(cx - 14.0, cy, cx - 4.0, cy, inner_col, 1.05);
        self.draw_beam_line(cx + 4.0, cy, cx + 14.0, cy, inner_col, 1.05);
        self.draw_beam_line(cx, cy - 14.0, cx, cy - 4.0, inner_col, 1.05);
        self.draw_beam_line(cx, cy + 4.0, cx, cy + 14.0, inner_col, 1.05);
    }

    fn render_cockpit_and_lasers(&mut self) {
        // Subtle X-Wing forward nose canopy struts at lower left/right
        self.draw_beam_line(0.0, 639.0, 108.0, 560.0, COL_BLUE, 0.75);
        self.draw_beam_line(767.0, 639.0, 660.0, 560.0, COL_BLUE, 0.75);
        self.draw_beam_line(108.0, 560.0, 660.0, 560.0, COL_BLUE, 0.55);

        // Converging 4-corner S-foil Quad-Laser bolts
        let cannons: [(f32, f32); 4] = [
            (24.0, 88.0),
            (WIDTH as f32 - 24.0, 88.0),
            (24.0, HEIGHT as f32 - 28.0),
            (WIDTH as f32 - 24.0, HEIGHT as f32 - 28.0),
        ];
        for i in 0..self.lasers.len() {
            let salvo = self.lasers[i];
            let p0 = (salvo.progress - 0.22).clamp(0.0, 1.0);
            let p1 = salvo.progress.clamp(0.0, 1.0);
            let col = if salvo.color_pair == 0 {
                COL_GREEN
            } else {
                COL_RED
            };
            for &(ox, oy) in &cannons {
                let x0 = ox + (salvo.target_x - ox) * p0;
                let y0 = oy + (salvo.target_y - oy) * p0;
                let x1 = ox + (salvo.target_x - ox) * p1;
                let y1 = oy + (salvo.target_y - oy) * p1;
                self.draw_beam_line(x0, y0, x1, y1, col, 1.25);
                let xm = ox + (salvo.target_x - ox) * ((p0 + p1) * 0.5);
                let ym = oy + (salvo.target_y - oy) * ((p0 + p1) * 0.5);
                self.draw_beam_line(xm, ym, x1, y1, COL_WHITE, 1.15);
            }
        }

        // Shield impact cockpit frame flash
        if self.shield_flash_timer > 0 {
            let g = (self.shield_flash_timer as f32 / 18.0).clamp(0.2, 1.2);
            self.draw_beam_line(6.0, 6.0, 761.0, 6.0, COL_RED, g);
            self.draw_beam_line(761.0, 6.0, 761.0, 633.0, COL_RED, g);
            self.draw_beam_line(761.0, 633.0, 6.0, 633.0, COL_RED, g);
            self.draw_beam_line(6.0, 633.0, 6.0, 6.0, COL_RED, g);
            self.draw_beam_line(6.0, 6.0, 96.0, 96.0, COL_YELLOW, g);
            self.draw_beam_line(761.0, 6.0, 671.0, 96.0, COL_YELLOW, g);
        }
    }

    fn render_playing_screen(&mut self) {
        self.render_starfield();

        match self.phase {
            MissionPhase::SpaceDogfight => {
                // Looming 3D Wireframe Death Star + Flanking Star Destroyer
                let ds_edges = self.models.death_star.clone();
                let sd_edges = self.models.star_destroyer.clone();
                let rot = self.frame_count as f32 * 0.007;
                let ds_scale = 82.0 + (self.phase_timer as f32 * 0.05).min(45.0);
                self.draw_model_3d(&ds_edges, [-155.0, 58.0, 620.0], ds_scale, rot, 0.14, 0.0);
                self.draw_model_3d(&sd_edges, [195.0, 82.0, 540.0], 2.2, -0.45, 0.10, 0.06);
            }
            MissionPhase::SurfaceApproach => {
                // Scrolling 3D perspective Death Star surface grid
                let grid_y = 0.0;
                for lane in -6..=6 {
                    let x = lane as f32 * 55.0;
                    self.draw_3d_segment([x, grid_y, 18.0], [x, grid_y, 880.0], COL_GREEN, 9);
                }
                for row in 0..12 {
                    let z = 30.0 + row as f32 * 80.0 - self.surface_scroll;
                    if z > Z_NEAR {
                        self.draw_3d_segment(
                            [-340.0, grid_y, z],
                            [340.0, grid_y, z],
                            COL_GREEN,
                            10,
                        );
                    }
                }

                // Render Surface Towers & Bunkers back-to-front
                let base_edges = self.models.tower_base.clone();
                let top_edges = self.models.tower_top.clone();
                let bunker_edges = self.models.bunker.clone();
                let objs = self.surface_objs.clone();
                for obj in objs.iter().rev() {
                    match obj.kind {
                        SurfaceKind::LaserTower => {
                            self.draw_model_3d(
                                &base_edges,
                                [obj.x, 0.0, obj.z],
                                1.15,
                                0.0,
                                0.0,
                                0.0,
                            );
                            if obj.top_alive {
                                self.draw_model_3d(
                                    &top_edges,
                                    [obj.x, 0.0, obj.z],
                                    1.15,
                                    0.0,
                                    0.0,
                                    0.0,
                                );
                            }
                        }
                        SurfaceKind::Bunker => {
                            if obj.top_alive {
                                self.draw_model_3d(
                                    &bunker_edges,
                                    [obj.x, 0.0, obj.z],
                                    1.15,
                                    0.0,
                                    0.0,
                                    0.0,
                                );
                            }
                        }
                    }
                }
            }
            MissionPhase::TrenchRun => {
                let z_end = self.exhaust_port_z.min(980.0);
                // Left & Right Trench Walls + Floor longitudinal girders
                for &y in &[TRENCH_FLOOR_Y, -28.0, 28.0, TRENCH_CEIL_Y] {
                    let col = if y == TRENCH_CEIL_Y { COL_CYAN } else { COL_BLUE };
                    self.draw_3d_segment([-TRENCH_HALF_W, y, 12.0], [-TRENCH_HALF_W, y, z_end], col, 13);
                    self.draw_3d_segment([TRENCH_HALF_W, y, 12.0], [TRENCH_HALF_W, y, z_end], col, 13);
                }
                for &fx in &[-60.0_f32, 0.0, 60.0] {
                    self.draw_3d_segment(
                        [fx, TRENCH_FLOOR_Y, 12.0],
                        [fx, TRENCH_FLOOR_Y, z_end],
                        COL_BLUE,
                        10,
                    );
                }

                // Scrolling vertical wall ribs & floor crossbars
                for r in 0..12 {
                    let z = 25.0 + r as f32 * 90.0 - self.trench_scroll;
                    if z > Z_NEAR && z < z_end {
                        self.draw_3d_segment(
                            [-TRENCH_HALF_W, TRENCH_FLOOR_Y, z],
                            [-TRENCH_HALF_W, TRENCH_CEIL_Y, z],
                            COL_CYAN,
                            11,
                        );
                        self.draw_3d_segment(
                            [TRENCH_HALF_W, TRENCH_FLOOR_Y, z],
                            [TRENCH_HALF_W, TRENCH_CEIL_Y, z],
                            COL_CYAN,
                            11,
                        );
                        self.draw_3d_segment(
                            [-TRENCH_HALF_W, TRENCH_FLOOR_Y, z],
                            [TRENCH_HALF_W, TRENCH_FLOOR_Y, z],
                            COL_BLUE,
                            10,
                        );
                    }
                }

                // Trench end bulkhead & glowing Thermal Exhaust Port!
                if self.exhaust_port_z < 980.0 && self.exhaust_port_z > Z_NEAR {
                    let ez = self.exhaust_port_z;
                    self.draw_3d_segment(
                        [-TRENCH_HALF_W, TRENCH_FLOOR_Y, ez],
                        [TRENCH_HALF_W, TRENCH_FLOOR_Y, ez],
                        COL_CYAN,
                        15,
                    );
                    self.draw_3d_segment(
                        [-TRENCH_HALF_W, TRENCH_CEIL_Y, ez],
                        [TRENCH_HALF_W, TRENCH_CEIL_Y, ez],
                        COL_CYAN,
                        15,
                    );
                    let port_edges = self.models.exhaust_port.clone();
                    self.draw_model_3d(
                        &port_edges,
                        [0.0, TRENCH_FLOOR_Y + 20.0, ez],
                        1.25,
                        0.0,
                        0.0,
                        self.frame_count as f32 * 0.03,
                    );
                }

                // Trench Gun Turrets (clipped before end bulkhead)
                let tur_edges = self.models.trench_turret.clone();
                let turrets = self.trench_turrets.clone();
                for tur in turrets.iter().rev() {
                    if tur.alive && tur.z < self.exhaust_port_z {
                        self.draw_model_3d(
                            &tur_edges,
                            [tur.x, tur.y, tur.z],
                            1.15,
                            0.0,
                            0.0,
                            0.0,
                        );
                    }
                }

                // 3D Catwalk Girder Barriers (clipped before end bulkhead)
                let catwalks = self.trench_catwalks.clone();
                for cw in catwalks.iter().rev() {
                    if cw.z < self.exhaust_port_z {
                        self.draw_model_3d(&cw.edges, [0.0, 0.0, cw.z], 1.0, 0.0, 0.0, 0.0);
                    }
                }
            }
            MissionPhase::DeathStarExplosion => {
                // Expanding double shockwave ring in 3D space
                let r = 24.0 + self.phase_timer as f32 * 3.1;
                let segs = 24;
                for i in 0..segs {
                    let a0 = (i as f32 / segs as f32) * TAU;
                    let a1 = ((i + 1) as f32 / segs as f32) * TAU;
                    self.draw_3d_segment(
                        [a0.cos() * r, a0.sin() * r * 0.45, 340.0 + a0.sin() * r],
                        [a1.cos() * r, a1.sin() * r * 0.45, 340.0 + a1.sin() * r],
                        COL_YELLOW,
                        15,
                    );
                }
            }
        }

        // TIE Fighters & Vader
        let tie_edges = self.models.tie.clone();
        let vader_edges = self.models.vader.clone();
        let ties = self.ties.clone();
        for tie in &ties {
            let model = if tie.is_vader { &vader_edges } else { &tie_edges };
            self.draw_model_3d(
                model,
                [tie.x, tie.y, tie.z],
                1.18,
                tie.yaw,
                0.0,
                tie.roll,
            );
        }

        // Spinning 3D Enemy Fireballs & Player Proton Torpedoes
        let fb_edges = self.models.fireball.clone();
        let fireballs = self.fireballs.clone();
        for fb in &fireballs {
            self.draw_model_3d(
                &fb_edges,
                [fb.x, fb.y, fb.z],
                1.25,
                fb.spin,
                fb.spin * 0.7,
                fb.spin,
            );
        }
        let torpedoes = self.torpedoes.clone();
        for torp in &torpedoes {
            self.draw_model_3d(
                &fb_edges,
                [torp.x, torp.y, torp.z],
                1.45,
                -torp.spin,
                torp.spin,
                torp.spin * 1.4,
            );
        }

        // 3D Vector Explosion Debris Shards
        let debris = self.debris.clone();
        for d in &debris {
            let fade = ((d.ttl as f32 / d.max_ttl.max(1) as f32) * 15.0).clamp(3.0, 15.0) as u8;
            let p1 = [
                d.pos[0] + d.dir[0] * d.len,
                d.pos[1] + d.dir[1] * d.len,
                d.pos[2] + d.dir[2] * d.len,
            ];
            self.draw_3d_segment(d.pos, p1, d.color, fade);
        }

        self.render_cockpit_and_lasers();
        self.render_flight_crosshair();
        self.render_hud();
    }

    fn render_attract_screen(&mut self) {
        // Strictly NO company name, NO copyright symbol, and NO year anywhere!
        self.render_starfield();

        let ds_edges = self.models.death_star.clone();
        let tie_edges = self.models.tie.clone();
        let vader_edges = self.models.vader.clone();
        let rot = self.frame_count as f32 * 0.009;

        // Cycle between Title + Leaderboard (first 320 frames) and Live Vector Dogfight Demo
        let show_demo = (self.state_timer % 560) >= 320;
        if show_demo {
            self.draw_model_3d(&ds_edges, [-160.0, 65.0, 560.0], 95.0, rot, 0.16, 0.0);
            let ties = self.ties.clone();
            for tie in &ties {
                let m = if tie.is_vader { &vader_edges } else { &tie_edges };
                self.draw_model_3d(m, [tie.x, tie.y, tie.z], 1.18, 0.0, 0.0, tie.roll);
            }
            self.render_cockpit_and_lasers();
            self.render_flight_crosshair();
        } else {
            // Rotating wireframe Death Star & flanking TIE Fighter framing the 3D vector logo
            self.draw_model_3d(&ds_edges, [310.0, 175.0, 620.0], 72.0, rot, 0.18, 0.0);
            self.draw_model_3d(
                &tie_edges,
                [-235.0, 118.0 + (rot * 2.5).sin() * 14.0, 340.0],
                0.95,
                0.28,
                0.0,
                (rot * 2.0).sin() * 0.2,
            );

            // Bold Double-Outline 3D Perspective "STAR WARS" Vector Logo
            let logo = self.models.logo.clone();
            let cx = CENTER_X;
            let cy = 152.0;
            let sx = 2.35;
            let sy = 1.95;
            for seg in &logo {
                let p0 = 1.0 - 0.0022 * seg.y0;
                let p1 = 1.0 - 0.0022 * seg.y1;
                let x0 = cx + seg.x0 * sx * p0;
                let y0 = cy - seg.y0 * sy;
                let x1 = cx + seg.x1 * sx * p1;
                let y1 = cy - seg.y1 * sy;
                // Warm 3D receding orange bevel shadow + blazing yellow primary vector stroke
                self.draw_beam_line(x0 * 0.985 + 6.0, y0 + 5.0, x1 * 0.985 + 6.0, y1 + 5.0, COL_ORANGE, 0.65);
                self.draw_beam_line(x0, y0, x1, y1, COL_YELLOW, 1.25);
            }

            // Top Rebel Pilots Leaderboard
            self.draw_vector_text_centered(276.0, STR_REBEL_PILOTS, 1.65, COL_CYAN);
            let entries = self.high_scores.clone();
            for (idx, e) in entries.iter().take(5).enumerate() {
                let init: String = e.initials.iter().collect();
                let row = format!(
                    "{}. {}   {:07}   WAVE {:02}",
                    idx + 1,
                    init,
                    e.score,
                    e.wave
                );
                let col = match idx {
                    0 => COL_YELLOW,
                    1 => COL_GREEN,
                    2 => COL_CYAN,
                    _ => COL_SILVER,
                };
                self.draw_vector_text_centered(322.0 + (idx as f32) * 34.0, &row, 1.4, col);
            }
        }

        // Blinking Start / Coin Prompt & Free Play Badge
        if (self.frame_count / 24) % 2 == 0 {
            let prompt = if self.free_play || self.credits > 0 {
                STR_PRESS_START
            } else {
                STR_1_COIN_1_PLAY
            };
            self.draw_vector_text_centered(536.0, prompt, 1.55, COL_YELLOW);
        }

        let credit_str = if self.free_play {
            STR_FREE_PLAY.to_string()
        } else {
            format!("CREDITS {:02}", self.credits)
        };
        self.draw_vector_text_centered(584.0, &credit_str, 1.45, COL_GREEN);
    }

    fn render_wave_select_screen(&mut self) {
        self.render_starfield();
        self.draw_vector_text_centered(86.0, STR_SELECT_WAVE, 2.1, COL_YELLOW);

        let tiers = [
            ("EASY", "WAVE 01", "BONUS 00000", COL_GREEN),
            ("MEDIUM", "WAVE 03", "BONUS 15000", COL_CYAN),
            ("HARD", "WAVE 05", "BONUS 35000", COL_RED),
        ];
        for (i, &(title, wv, bon, col)) in tiers.iter().enumerate() {
            let bx = 138.0 + (i as f32) * 246.0;
            let by = 290.0;
            let selected = i == self.wave_select_idx;
            let frame_col = if selected { COL_WHITE } else { col };
            let gain = if selected { 1.25 } else { 0.7 };
            let hw = 98.0;
            let hh = 92.0;
            self.draw_beam_line(bx - hw, by - hh, bx + hw, by - hh, frame_col, gain);
            self.draw_beam_line(bx + hw, by - hh, bx + hw, by + hh, frame_col, gain);
            self.draw_beam_line(bx + hw, by + hh, bx - hw, by + hh, frame_col, gain);
            self.draw_beam_line(bx - hw, by + hh, bx - hw, by - hh, frame_col, gain);

            self.draw_vector_text(bx - 56.0, by - 58.0, title, 1.5, col);
            self.draw_vector_text(bx - 62.0, by - 10.0, wv, 1.5, COL_YELLOW);
            self.draw_vector_text(bx - 74.0, by + 38.0, bon, 1.15, COL_SILVER);
        }

        self.draw_vector_text_centered(
            470.0,
            "LEFT OR RIGHT TO SELECT - FIRE TO LAUNCH X-WING",
            1.25,
            COL_CYAN,
        );
    }

    fn render_high_score_entry_screen(&mut self) {
        self.render_starfield();
        self.draw_vector_text_centered(120.0, STR_ENTER_INITIALS, 1.65, COL_YELLOW);
        self.draw_vector_text_centered(
            182.0,
            &format!("FINAL SCORE {:07}   WAVE {:02}", self.score, self.wave),
            1.5,
            COL_CYAN,
        );

        for i in 0..3 {
            let x = CENTER_X - 78.0 + (i as f32) * 64.0;
            let ch = self.hs_initials[i].to_string();
            let active = i == self.hs_cursor;
            let col = if active { COL_GREEN } else { COL_WHITE };
            self.draw_vector_text(x, 290.0, &ch, 3.6, col);
            if active {
                self.draw_beam_line(x - 4.0, 344.0, x + 34.0, 344.0, COL_YELLOW, 1.2);
            }
        }

        self.draw_vector_text_centered(
            440.0,
            "STICK TO CHANGE LETTER - FIRE TO CONFIRM",
            1.25,
            COL_SILVER,
        );
    }

    fn render_game_over_screen(&mut self) {
        self.render_starfield();
        self.draw_vector_text_centered(230.0, "GAME OVER", 2.8, COL_RED);
        self.draw_vector_text_centered(316.0, STR_GAME_OVER, 1.45, COL_CYAN);
        self.draw_vector_text_centered(
            386.0,
            &format!("FINAL SCORE {:07}", self.score),
            1.65,
            COL_YELLOW,
        );
    }
}
