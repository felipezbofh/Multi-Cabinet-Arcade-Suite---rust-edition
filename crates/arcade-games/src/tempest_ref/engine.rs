#![allow(dead_code, unused_imports, clippy::all)]
//! Standalone native Color-Quadrascan Tempest arcade simulation and 3D tube vector renderer.

use crate::tempest_ref::assets::{
    char_to_glyph, tube_def_for_level, TubeShapeDef, VecSeg, CLAW_SEGS, ENEMY_SHOT_SEGS,
    FLIPPER_SEGS, FONT_CHAR_ADVANCE, FUSEBALL_SEGS, PLAYER_SHOT_SEGS, PULSAR_SEGS, SHRAPNEL_FRAMES,
    SPIKER_SEGS, TANKER_SEGS,
};
use crate::tempest_ref::audio::{SfxKind, TempestAudio};
use crate::tempest_ref::gpu::GpuAccelerator;

pub const SCREEN_WIDTH: usize = 768;
pub const SCREEN_HEIGHT: usize = 640;
pub const RIM_DEPTH: f32 = 15.0;
pub const MAX_SHOTS: usize = 8;

pub fn shape_for_level(level: u32) -> &'static [(f32, f32)] {
    tube_def_for_level(level).vertices
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub rotate_left: bool,
    pub rotate_right: bool,
    pub fire: bool,
    pub zap: bool,
    pub p2_rotate_left: bool,
    pub p2_rotate_right: bool,
    pub p2_fire: bool,
    pub p2_zap: bool,
    pub coin1: bool,
    pub coin2: bool,
    pub start1: bool,
    pub start2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Attract,
    WaveSelect,
    Playing,
    LevelClear,
    PlayerDeath,
    HighScoreEntry,
    GameOver,
}

const WAVE_SELECT_LEVELS: [u32; 8] = [1, 3, 5, 7, 9, 11, 13, 15];

#[derive(Clone, Debug)]
pub struct AttractDemo {
    pub level: u32,
    pub claw_lane: f32,
    pub fire_cd: u8,
    pub spawn_cd: u8,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<PlayerShot>,
    pub spikes: Vec<Spike>,
    pub explosions: Vec<Explosion>,
}

impl AttractDemo {
    fn new(level: u32) -> Self {
        Self {
            level,
            claw_lane: 0.0,
            fire_cd: 0,
            spawn_cd: 10,
            enemies: Vec::new(),
            shots: Vec::new(),
            spikes: Vec::new(),
            explosions: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Flipper,
    Tanker,
    Spiker,
    Pulsar,
    Fuseball,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub lane: f32,
    pub depth: f32, // 0.0 = far pit, 15.0 = outer rim
    pub move_timer: i32,
    pub flip_timer: i32,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct PlayerShot {
    pub lane: i32,
    pub depth: f32,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct EnemyPulse {
    pub lane: i32,
    pub depth: f32,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct Spike {
    pub lane: f32,
    pub max_depth: f32, // grows from 0.0 toward RIM_DEPTH (15.0)
}

#[derive(Clone, Debug)]
pub struct Explosion {
    pub x: f32,
    pub y: f32,
    pub color: [u8; 3],
    pub timer: u16,
}

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub score: u32,
    pub level: u32,
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub score: u32,
    pub lives: i32,
    pub level: u32,
    pub next_extra_life: u32,
}

impl PlayerState {
    pub fn new() -> Self {
        Self {
            score: 0,
            lives: 3,
            level: 1,
            next_extra_life: 20_000,
        }
    }
}

impl Default for PlayerState {
    fn default() -> Self {
        Self::new()
    }
}

pub struct TempestGame {
    pub mode: GameMode,
    pub free_play: bool,
    pub credits: u8,
    pub two_player: bool,
    pub active_player: usize,
    pub players: [PlayerState; 2],
    pub high_score: u32,
    pub high_scores: Vec<HighScoreEntry>,

    // Active tube & player Claw state
    pub level: u32,
    pub lanes: usize,
    pub closed_tube: bool,
    pub player_lane: f32,
    pub fire_cooldown: u8,
    pub zapper_available: bool,
    pub zapper_recharge_available: bool,
    pub zap_flash_timer: u8,
    pub pulsar_energized: bool,

    // Wave select & Attract AI demo
    pub wave_select_idx: usize,
    pub wave_select_cooldown: u8,
    pub wave_select_idle: u16,
    pub attract_demo: AttractDemo,

    // Entities
    pub spawn_queue: Vec<EnemyKind>,
    pub spawn_timer: u16,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<PlayerShot>,
    pub pulses: Vec<EnemyPulse>,
    pub spikes: Vec<Spike>,
    pub explosions: Vec<Explosion>,

    // Warp / state timers
    pub state_timer: u16,
    pub warp_progress: f32,
    pub frame_count: u64,

    // High score entry
    pub hs_initials: [char; 3],
    pub hs_cursor: usize,
    pub hs_cooldown: u8,

    rng_state: u64,
    prev_inputs: GameInputs,

    pub audio: TempestAudio,
    pub audio_samples: Vec<f32>,
    pub gpu: GpuAccelerator,
    beam_rgba: Vec<u8>,
    phosphor_rgba: Vec<u8>,
    pub framebuffer: Vec<u8>,
}

impl TempestGame {
    pub fn new(free_play: bool) -> Self {
        let high_scores = vec![
            HighScoreEntry { initials: ['T', 'M', 'P'], score: 42_800, level: 9 },
            HighScoreEntry { initials: ['V', 'E', 'C'], score: 31_500, level: 7 },
            HighScoreEntry { initials: ['Z', 'A', 'P'], score: 22_400, level: 5 },
            HighScoreEntry { initials: ['C', 'L', 'W'], score: 15_900, level: 4 },
            HighScoreEntry { initials: ['R', 'I', 'M'], score: 9_800, level: 2 },
        ];
        let byte_len = SCREEN_WIDTH * SCREEN_HEIGHT * 4;
        let mut game = Self {
            mode: GameMode::Attract,
            free_play,
            credits: 0,
            two_player: false,
            active_player: 0,
            players: [PlayerState::new(), PlayerState::new()],
            high_score: 42_800,
            high_scores,
            level: 1,
            lanes: 16,
            closed_tube: true,
            player_lane: 0.0,
            fire_cooldown: 0,
            zapper_available: true,
            zapper_recharge_available: false,
            zap_flash_timer: 0,
            pulsar_energized: false,
            wave_select_idx: 0,
            wave_select_cooldown: 0,
            wave_select_idle: 0,
            attract_demo: AttractDemo::new(1),
            spawn_queue: Vec::new(),
            spawn_timer: 30,
            enemies: Vec::new(),
            shots: Vec::new(),
            pulses: Vec::new(),
            spikes: Vec::new(),
            explosions: Vec::new(),
            state_timer: 0,
            warp_progress: 0.0,
            frame_count: 0,
            hs_initials: ['A', 'A', 'A'],
            hs_cursor: 0,
            hs_cooldown: 0,
            rng_state: 0x7E49_E570_CAFE_BEEF,
            prev_inputs: GameInputs::default(),
            audio: TempestAudio::new(),
            audio_samples: Vec::with_capacity(735),
            gpu: GpuAccelerator::new(SCREEN_WIDTH, SCREEN_HEIGHT),
            beam_rgba: vec![0u8; byte_len],
            phosphor_rgba: vec![0u8; byte_len],
            framebuffer: vec![0u8; byte_len],
        };
        game.render();
        game
    }

    pub fn cur_player(&self) -> &PlayerState {
        &self.players[self.active_player]
    }

    pub fn cur_player_mut(&mut self) -> &mut PlayerState {
        &mut self.players[self.active_player]
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.two_player = false;
        self.active_player = 0;
        self.players = [PlayerState::new(), PlayerState::new()];
        self.enemies.clear();
        self.shots.clear();
        self.pulses.clear();
        self.spikes.clear();
        self.explosions.clear();
        self.wave_select_idx = 0;
        self.wave_select_cooldown = 0;
        self.wave_select_idle = 0;
        self.attract_demo = AttractDemo::new(1);
        self.audio.stop_all();
        self.phosphor_rgba.fill(0);
        self.render();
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
                p.next_extra_life = p.next_extra_life.saturating_add(20_000);
                extra = true;
            }
            if p.score > self.high_score {
                self.high_score = p.score;
            }
        }
        if extra {
            self.audio.play_sfx(SfxKind::ExtraLife);
        }
    }

    pub fn load_level(&mut self, lvl: u32) {
        self.level = lvl.max(1);
        self.players[self.active_player].level = self.level;
        let def = tube_def_for_level(self.level);
        self.lanes = def.lane_count();
        self.closed_tube = def.closed;
        self.player_lane = (self.lanes / 2) as f32;
        self.fire_cooldown = 0;
        self.zapper_available = true;
        self.zapper_recharge_available = false;
        self.zap_flash_timer = 0;
        self.pulsar_energized = false;
        self.warp_progress = 0.0;

        self.enemies.clear();
        self.shots.clear();
        self.pulses.clear();
        self.spikes.clear();
        self.explosions.clear();

        // Populate authentic escalating wave spawn queue
        self.spawn_queue.clear();
        let total = (10 + self.level * 2).min(28) as usize;
        for i in 0..total {
            let kind = if self.level >= 5 && i % 7 == 6 {
                EnemyKind::Fuseball
            } else if self.level >= 3 && i % 5 == 4 {
                EnemyKind::Pulsar
            } else if self.level >= 2 && i % 4 == 3 {
                EnemyKind::Spiker
            } else if i % 3 == 2 {
                EnemyKind::Tanker
            } else {
                EnemyKind::Flipper
            };
            self.spawn_queue.push(kind);
        }
        self.spawn_timer = 20;
    }

    fn start_game(&mut self, two_player: bool) {
        self.start_game_at_level(two_player, 1);
    }

    fn start_game_at_level(&mut self, two_player: bool, start_level: u32) {
        self.two_player = two_player;
        self.active_player = 0;
        self.players = [PlayerState::new(), PlayerState::new()];
        let bonus = wave_start_bonus(start_level);
        if bonus > 0 {
            self.players[0].score = bonus;
            if two_player {
                self.players[1].score = bonus;
            }
        }
        self.load_level(start_level);
        self.mode = GameMode::Playing;
        self.audio.play_sfx(SfxKind::StartGame);
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin_edge = (inputs.coin1 && !self.prev_inputs.coin1)
            || (inputs.coin2 && !self.prev_inputs.coin2);
        let start1_edge = inputs.start1 && !self.prev_inputs.start1;
        let start2_edge = inputs.start2 && !self.prev_inputs.start2;

        if coin_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.audio.play_sfx(SfxKind::Coin);
        }

        for ex in &mut self.explosions {
            ex.timer = ex.timer.saturating_sub(1);
        }
        self.explosions.retain(|e| e.timer > 0);
        if self.zap_flash_timer > 0 {
            self.zap_flash_timer -= 1;
        }

        match self.mode {
            GameMode::Attract => {
                self.update_attract_demo();
                let rot_edge = (inputs.rotate_left && !self.prev_inputs.rotate_left)
                    || (inputs.rotate_right && !self.prev_inputs.rotate_right);
                if start1_edge && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.start_game(false);
                } else if start2_edge && (self.free_play || self.credits >= 2) {
                    if !self.free_play {
                        self.credits -= 2;
                    }
                    self.start_game(true);
                } else if rot_edge && (self.free_play || self.credits >= 1) {
                    self.wave_select_cooldown = 8;
                    self.wave_select_idle = 600;
                    self.mode = GameMode::WaveSelect;
                    self.audio.play_sfx(SfxKind::LaneStep);
                }
            }
            GameMode::WaveSelect => {
                self.update_wave_select(&inputs, start1_edge, start2_edge);
            }
            GameMode::Playing => {
                self.update_playing(&inputs);
            }
            GameMode::LevelClear => {
                self.update_level_clear(&inputs);
            }
            GameMode::PlayerDeath => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.finish_player_death();
                }
            }
            GameMode::HighScoreEntry => {
                self.update_high_score_entry(&inputs);
            }
            GameMode::GameOver => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.mode = GameMode::Attract;
                }
            }
        }

        self.prev_inputs = inputs;
        self.audio.step_frame_audio(&mut self.audio_samples);
        self.render();
    }

    fn active_controls(&self, inp: &GameInputs) -> (bool, bool, bool, bool, bool, bool) {
        let p2 = self.two_player && self.active_player == 1;
        if p2 {
            (
                inp.p2_rotate_left || inp.rotate_left,
                inp.p2_rotate_right || inp.rotate_right,
                inp.p2_fire || inp.fire,
                (inp.p2_fire && !self.prev_inputs.p2_fire) || (inp.fire && !self.prev_inputs.fire),
                inp.p2_zap || inp.zap,
                (inp.p2_zap && !self.prev_inputs.p2_zap) || (inp.zap && !self.prev_inputs.zap),
            )
        } else {
            (
                inp.rotate_left,
                inp.rotate_right,
                inp.fire,
                inp.fire && !self.prev_inputs.fire,
                inp.zap,
                inp.zap && !self.prev_inputs.zap,
            )
        }
    }

    fn move_claw(&mut self, rot_l: bool, rot_r: bool) {
        let prev_lane = self.player_lane.round() as i32;
        let speed = 0.24;
        if rot_l && !rot_r {
            self.player_lane -= speed;
        } else if rot_r && !rot_l {
            self.player_lane += speed;
        }

        let n = self.lanes.max(1) as f32;
        if self.closed_tube {
            self.player_lane = self.player_lane.rem_euclid(n);
        } else {
            self.player_lane = self.player_lane.clamp(0.0, (n - 1.0).max(0.0));
        }

        let new_lane = self.player_lane.round() as i32;
        if new_lane != prev_lane {
            self.audio.play_sfx(SfxKind::LaneStep);
        }
    }

    fn current_lane_idx(&self) -> i32 {
        let n = self.lanes.max(1) as i32;
        if self.closed_tube {
            (self.player_lane.round() as i32).rem_euclid(n)
        } else {
            (self.player_lane.round() as i32).clamp(0, n - 1)
        }
    }

    fn update_playing(&mut self, inputs: &GameInputs) {
        let (rot_l, rot_r, fire_held, fire_edge, _zap_held, zap_edge) =
            self.active_controls(inputs);

        // 1. Rotate Claw around rim
        self.move_claw(rot_l, rot_r);
        let cur_lane = self.current_lane_idx();

        // 2. Superzapper! (1st use clears all enemies; 2nd use clears 1 enemy)
        if zap_edge && (self.zapper_available || self.zapper_recharge_available) {
            let full_clear = self.zapper_available;
            if full_clear {
                self.zapper_available = false;
                self.zapper_recharge_available = true;
            } else {
                self.zapper_recharge_available = false;
            }
            self.zap_flash_timer = if full_clear { 14 } else { 8 };
            self.audio.play_sfx(SfxKind::Zap);
            let mut zapped_count = 0u32;
            let def = tube_def_for_level(self.level);
            let mut blasts = Vec::new();
            if full_clear {
                for e in &mut self.enemies {
                    if e.active {
                        e.active = false;
                        zapped_count += 1;
                        let (ex, ey, _) = lane_depth_screen_pos(def, e.lane.round() as i32, e.depth);
                        blasts.push((ex, ey));
                    }
                }
            } else {
                // 2nd Superzapper use: destroy 1 active enemy (closest to rim)
                let target_idx = self
                    .enemies
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.active)
                    .max_by(|(_, a), (_, b)| {
                        a.depth
                            .partial_cmp(&b.depth)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i);
                if let Some(ti) = target_idx {
                    let e = &mut self.enemies[ti];
                    e.active = false;
                    zapped_count = 1;
                    let (ex, ey, _) = lane_depth_screen_pos(def, e.lane.round() as i32, e.depth);
                    blasts.push((ex, ey));
                }
            }
            for (bx, by) in blasts {
                self.explosions.push(Explosion {
                    x: bx,
                    y: by,
                    color: [255, 255, 140],
                    timer: 18,
                });
            }
            if zapped_count > 0 {
                self.add_score(zapped_count * 100);
            }
        }

        // 3. Fire player shots down active lane
        if self.fire_cooldown > 0 {
            self.fire_cooldown -= 1;
        }
        if (fire_edge || (fire_held && self.fire_cooldown == 0)) && self.shots.len() < MAX_SHOTS {
            self.shots.push(PlayerShot {
                lane: cur_lane,
                depth: RIM_DEPTH - 0.35,
                active: true,
            });
            self.fire_cooldown = 6;
            self.audio.play_sfx(SfxKind::Fire);
        }

        // 4. Advance player shots inward (`depth` decreases from 15.0 -> 0.0)
        for s in &mut self.shots {
            if !s.active {
                continue;
            }
            s.depth -= 0.72;
            if s.depth < 0.0 {
                s.active = false;
            }
        }

        // 5. Spawn enemies from queue at pit (`depth = 0.0`)
        if !self.spawn_queue.is_empty() {
            if self.spawn_timer > 0 {
                self.spawn_timer -= 1;
            } else if self.enemies.iter().filter(|e| e.active).count() < 7 {
                let kind = self.spawn_queue.remove(0);
                let lane = (self.next_rand() as usize % self.lanes.max(1)) as f32;
                self.enemies.push(Enemy {
                    kind,
                    lane,
                    depth: 0.2,
                    move_timer: 18,
                    flip_timer: 42,
                    active: true,
                });
                let cd = 48u16.saturating_sub(self.level.min(10) as u16 * 3).max(16);
                self.spawn_timer = cd;
            }
        }

        // 6. Update enemies
        self.pulsar_energized = (self.frame_count / 36) % 3 == 0
            && self
                .enemies
                .iter()
                .any(|e| e.active && e.kind == EnemyKind::Pulsar);
        if self.pulsar_energized && (self.frame_count % 36 == 0) {
            self.audio.play_sfx(SfxKind::Pulse);
        }

        let climb_speed = (0.045 + self.level.min(12) as f32 * 0.0045).min(0.11);
        let lanes_i = self.lanes.max(1) as i32;
        let closed = self.closed_tube;

        for idx in 0..self.enemies.len() {
            if !self.enemies[idx].active {
                continue;
            }
            let kind = self.enemies[idx].kind;

            match kind {
                EnemyKind::Spiker => {
                    self.enemies[idx].depth += climb_speed * 1.15;
                    let slane = self.enemies[idx].lane.round() as i32;
                    let d = self.enemies[idx].depth.min(RIM_DEPTH);
                    if let Some(sp) = self
                        .spikes
                        .iter_mut()
                        .find(|sp| sp.lane.round() as i32 == slane)
                    {
                        if d > sp.max_depth {
                            sp.max_depth = d;
                        }
                    } else {
                        self.spikes.push(Spike {
                            lane: slane as f32,
                            max_depth: d,
                        });
                    }

                    if self.enemies[idx].depth >= RIM_DEPTH {
                        self.audio.play_sfx(SfxKind::SpikerPlant);
                        self.enemies[idx].active = false;
                        continue;
                    }
                }
                _ => {
                    if self.enemies[idx].depth < RIM_DEPTH {
                        self.enemies[idx].depth = (self.enemies[idx].depth + climb_speed).min(RIM_DEPTH);
                    }
                }
            }

            // Lane flipping for Flippers, Pulsars, Fuseballs:
            // Counts down when `flip_timer > 0` (and arms automatically once at the rim).
            if matches!(kind, EnemyKind::Flipper | EnemyKind::Pulsar | EnemyKind::Fuseball) {
                if self.enemies[idx].flip_timer > 0 {
                    self.enemies[idx].flip_timer -= 1;
                    if self.enemies[idx].flip_timer == 0 {
                        let el = self.enemies[idx].lane.round() as i32;
                        let dir = if closed {
                            let diff = (cur_lane - el).rem_euclid(lanes_i);
                            if diff == 0 {
                                if (self.next_rand() & 1) == 0 { 1 } else { -1 }
                            } else if diff <= lanes_i / 2 {
                                1
                            } else {
                                -1
                            }
                        } else if cur_lane >= el {
                            1
                        } else {
                            -1
                        };
                        let mut nl = el + dir;
                        if closed {
                            nl = nl.rem_euclid(lanes_i);
                        } else {
                            nl = nl.clamp(0, lanes_i - 1);
                        }
                        self.enemies[idx].lane = nl as f32;
                        if kind == EnemyKind::Fuseball {
                            self.audio.play_sfx(SfxKind::Fuseball);
                        }
                        self.enemies[idx].flip_timer = if self.enemies[idx].depth >= RIM_DEPTH - 0.1 {
                            18
                        } else {
                            44
                        };
                    }
                } else if self.enemies[idx].depth >= RIM_DEPTH - 0.1 {
                    self.enemies[idx].flip_timer = 16;
                }
            }

            // Tanker reaching rim splits into two Flippers!
            if kind == EnemyKind::Tanker && self.enemies[idx].depth >= RIM_DEPTH - 0.05 {
                let base_l = self.enemies[idx].lane.round() as i32;
                self.enemies[idx].active = false;
                self.spawn_split_flippers(base_l, RIM_DEPTH - 0.4);
                continue;
            }

            // Occasional enemy plasma pulse upward
            if self.enemies[idx].move_timer > 0 {
                self.enemies[idx].move_timer -= 1;
            } else {
                self.enemies[idx].move_timer = 95;
                if self.pulses.len() < 4 && self.enemies[idx].depth < RIM_DEPTH - 2.0 {
                    self.pulses.push(EnemyPulse {
                        lane: self.enemies[idx].lane.round() as i32,
                        depth: self.enemies[idx].depth,
                        active: true,
                    });
                }
            }
        }

        // 7. Advance enemy pulses outward toward rim (`depth` -> 15.0)
        for p in &mut self.pulses {
            if !p.active {
                continue;
            }
            p.depth += 0.18;
            if p.depth > RIM_DEPTH + 0.3 {
                p.active = false;
            }
        }

        // 8. Shot collisions against enemies, enemy pulses, and spikes
        self.resolve_shot_collisions();

        // 9. Player Claw rim collisions
        if self.check_player_killed(cur_lane) {
            self.trigger_player_death(cur_lane);
            return;
        }

        self.enemies.retain(|e| e.active);
        self.shots.retain(|s| s.active);
        self.pulses.retain(|p| p.active);
        self.spikes.retain(|sp| sp.max_depth > 0.4);

        // 10. Check wave clear -> 3D tube zoom warp!
        if self.spawn_queue.is_empty() && self.enemies.is_empty() && self.pulses.is_empty() {
            self.mode = GameMode::LevelClear;
            self.state_timer = 90;
            self.warp_progress = 0.0;
            self.audio.play_sfx(SfxKind::LevelClear);
        }
    }

    fn spawn_split_flippers(&mut self, base_lane: i32, depth: f32) {
        let n = self.lanes.max(1) as i32;
        let l1 = if self.closed_tube {
            (base_lane - 1).rem_euclid(n)
        } else {
            (base_lane - 1).clamp(0, n - 1)
        };
        let l2 = if self.closed_tube {
            (base_lane + 1).rem_euclid(n)
        } else {
            (base_lane + 1).clamp(0, n - 1)
        };
        for lane in [l1, l2] {
            self.enemies.push(Enemy {
                kind: EnemyKind::Flipper,
                lane: lane as f32,
                depth,
                move_timer: 60,
                flip_timer: 26,
                active: true,
            });
        }
    }

    fn resolve_shot_collisions(&mut self) {
        let def = tube_def_for_level(self.level);
        let mut score_gain = 0u32;
        let mut splits: Vec<(i32, f32)> = Vec::new();
        let mut hit_sfx = false;

        for s in &mut self.shots {
            if !s.active {
                continue;
            }

            // Shots vs Enemies
            let mut hit_enemy = false;
            for e in &mut self.enemies {
                if !e.active {
                    continue;
                }
                if e.lane.round() as i32 == s.lane && (e.depth - s.depth).abs() <= 1.05 {
                    e.active = false;
                    s.active = false;
                    hit_enemy = true;
                    hit_sfx = true;
                    let pts = match e.kind {
                        EnemyKind::Flipper => 150,
                        EnemyKind::Tanker => {
                            splits.push((s.lane, e.depth));
                            100
                        }
                        EnemyKind::Spiker => 50,
                        EnemyKind::Pulsar => 200,
                        EnemyKind::Fuseball => {
                            if e.depth < 5.0 {
                                750
                            } else if e.depth < 10.0 {
                                500
                            } else {
                                250
                            }
                        }
                    };
                    score_gain += pts;
                    let (ex, ey, _) = lane_depth_screen_pos(def, s.lane, e.depth);
                    self.explosions.push(Explosion {
                        x: ex,
                        y: ey,
                        color: enemy_color(e.kind),
                        timer: 16,
                    });
                    break;
                }
            }
            if hit_enemy {
                continue;
            }

            // Shots vs Enemy Pulses
            for p in &mut self.pulses {
                if p.active && p.lane == s.lane && (p.depth - s.depth).abs() <= 0.9 {
                    p.active = false;
                    s.active = false;
                    score_gain += 25;
                    hit_sfx = true;
                    break;
                }
            }
            if !s.active {
                continue;
            }

            // Shots vs Green Spikes (chip spike down!)
            for sp in &mut self.spikes {
                if sp.lane.round() as i32 == s.lane && s.depth <= sp.max_depth {
                    sp.max_depth -= 1.8;
                    s.active = false;
                    score_gain += 10;
                    hit_sfx = true;
                    break;
                }
            }
        }

        for (lane, depth) in splits {
            self.spawn_split_flippers(lane, depth);
        }
        if hit_sfx {
            self.audio.play_sfx(SfxKind::EnemyHit);
        }
        if score_gain > 0 {
            self.add_score(score_gain);
        }
    }

    fn check_player_killed(&self, cur_lane: i32) -> bool {
        for e in &self.enemies {
            if e.active && e.lane.round() as i32 == cur_lane && e.depth >= RIM_DEPTH - 0.45 {
                return true;
            }
        }
        for p in &self.pulses {
            if p.active && p.lane == cur_lane && p.depth >= RIM_DEPTH - 0.4 {
                return true;
            }
        }
        if self.pulsar_energized
            && self
                .enemies
                .iter()
                .any(|e| e.active && e.kind == EnemyKind::Pulsar && e.lane.round() as i32 == cur_lane)
        {
            return true;
        }
        false
    }

    fn trigger_player_death(&mut self, cur_lane: i32) {
        let def = tube_def_for_level(self.level);
        let (cx, cy, _) = lane_depth_screen_pos(def, cur_lane, RIM_DEPTH);
        self.explosions.push(Explosion {
            x: cx,
            y: cy,
            color: [255, 240, 60],
            timer: 38,
        });
        self.audio.play_sfx(SfxKind::PlayerExplosion);
        self.mode = GameMode::PlayerDeath;
        self.state_timer = 65;
    }

    fn finish_player_death(&mut self) {
        self.players[self.active_player].lives -= 1;
        if self.two_player {
            let other = 1 - self.active_player;
            if self.players[other].lives > 0 {
                self.active_player = other;
            }
        }

        if self.players[self.active_player].lives <= 0 {
            let sc = self.players[self.active_player].score;
            let qualifies = sc > 0
                && (self.high_scores.len() < 5
                    || sc > self.high_scores.last().map(|h| h.score).unwrap_or(0));
            if qualifies {
                self.hs_initials = ['A', 'A', 'A'];
                self.hs_cursor = 0;
                self.hs_cooldown = 10;
                self.mode = GameMode::HighScoreEntry;
            } else {
                self.mode = GameMode::GameOver;
                self.state_timer = 120;
            }
        } else {
            let lv = self.players[self.active_player].level;
            self.load_level(lv);
            self.mode = GameMode::Playing;
        }
    }

    fn update_level_clear(&mut self, inputs: &GameInputs) {
        let (rot_l, rot_r, fire_held, fire_edge, _, _) = self.active_controls(inputs);
        self.move_claw(rot_l, rot_r);
        let cur_lane = self.current_lane_idx();

        if self.fire_cooldown > 0 {
            self.fire_cooldown -= 1;
        }
        if (fire_edge || (fire_held && self.fire_cooldown == 0)) && self.shots.len() < MAX_SHOTS {
            self.shots.push(PlayerShot {
                lane: cur_lane,
                depth: RIM_DEPTH - 0.35,
                active: true,
            });
            self.fire_cooldown = 6;
            self.audio.play_sfx(SfxKind::Fire);
        }
        for s in &mut self.shots {
            s.depth -= 0.85;
            if s.depth < 0.0 {
                s.active = false;
            }
        }
        self.resolve_shot_collisions();
        self.shots.retain(|s| s.active);
        self.spikes.retain(|sp| sp.max_depth > 0.4);

        // Warp inward along the tube!
        if self.state_timer > 0 {
            self.state_timer -= 1;
            self.warp_progress = 1.0 - (self.state_timer as f32 / 90.0);
            let claw_warp_depth = RIM_DEPTH * (1.0 - self.warp_progress);
            for sp in &self.spikes {
                if sp.lane.round() as i32 == cur_lane && claw_warp_depth <= sp.max_depth {
                    self.trigger_player_death(cur_lane);
                    return;
                }
            }
        } else {
            let next_lvl = self.level + 1;
            self.load_level(next_lvl);
            self.mode = GameMode::Playing;
        }
    }

    fn update_wave_select(&mut self, inputs: &GameInputs, start1_edge: bool, start2_edge: bool) {
        let fire_edge = inputs.fire && !self.prev_inputs.fire;
        if self.wave_select_cooldown > 0 {
            self.wave_select_cooldown -= 1;
        }
        if self.wave_select_cooldown == 0 {
            if inputs.rotate_right {
                self.wave_select_idx = (self.wave_select_idx + 1) % WAVE_SELECT_LEVELS.len();
                self.wave_select_cooldown = 10;
                self.wave_select_idle = 600;
                self.audio.play_sfx(SfxKind::LaneStep);
            } else if inputs.rotate_left {
                self.wave_select_idx =
                    (self.wave_select_idx + WAVE_SELECT_LEVELS.len() - 1) % WAVE_SELECT_LEVELS.len();
                self.wave_select_cooldown = 10;
                self.wave_select_idle = 600;
                self.audio.play_sfx(SfxKind::LaneStep);
            }
        }

        let chosen = WAVE_SELECT_LEVELS[self.wave_select_idx];
        if (fire_edge || start1_edge) && (self.free_play || self.credits >= 1) {
            if !self.free_play {
                self.credits -= 1;
            }
            self.start_game_at_level(false, chosen);
            return;
        }
        if start2_edge && (self.free_play || self.credits >= 2) {
            if !self.free_play {
                self.credits -= 2;
            }
            self.start_game_at_level(true, chosen);
            return;
        }

        if self.wave_select_idle > 0 {
            self.wave_select_idle -= 1;
        } else {
            self.mode = GameMode::Attract;
        }
    }

    fn update_attract_demo(&mut self) {
        // Cycle demo web shapes every 360 frames across iconic closed/open webs
        const DEMO_WEBS: [u32; 6] = [1, 4, 5, 6, 13, 8];
        let web_idx = ((self.frame_count / 360) as usize) % DEMO_WEBS.len();
        let target_lvl = DEMO_WEBS[web_idx];
        if self.attract_demo.level != target_lvl {
            self.attract_demo = AttractDemo::new(target_lvl);
        }

        let def = tube_def_for_level(self.attract_demo.level);
        let n_lanes = def.lane_count().max(1);
        let n_i = n_lanes as i32;
        let closed = def.closed;

        // Spawn Flippers, Tankers, Spikers, Pulsars in the demo pit
        if self.attract_demo.spawn_cd > 0 {
            self.attract_demo.spawn_cd -= 1;
        } else if self.attract_demo.enemies.len() < 6 {
            let r = self.next_rand();
            let lane = (r as usize % n_lanes) as f32;
            let kind = match (r >> 8) % 5 {
                0 | 1 => EnemyKind::Flipper,
                2 => EnemyKind::Tanker,
                3 => EnemyKind::Spiker,
                _ => EnemyKind::Pulsar,
            };
            self.attract_demo.enemies.push(Enemy {
                kind,
                lane,
                depth: 0.4,
                move_timer: 40,
                flip_timer: 38,
                active: true,
            });
            self.attract_demo.spawn_cd = 26;
        }

        // AI Blaster steers toward the highest-depth enemy and fires down its lane
        let target_lane = self
            .attract_demo
            .enemies
            .iter()
            .filter(|e| e.active)
            .max_by(|a, b| {
                a.depth
                    .partial_cmp(&b.depth)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|e| e.lane.round() as i32)
            .unwrap_or(((self.frame_count / 24) as i32) % n_i);

        let cur_lane = if closed {
            (self.attract_demo.claw_lane.round() as i32).rem_euclid(n_i)
        } else {
            (self.attract_demo.claw_lane.round() as i32).clamp(0, n_i - 1)
        };

        let dir = if cur_lane == target_lane {
            0.0
        } else if closed {
            let diff = (target_lane - cur_lane).rem_euclid(n_i);
            if diff <= n_i / 2 { 1.0 } else { -1.0 }
        } else if target_lane > cur_lane {
            1.0
        } else {
            -1.0
        };
        self.attract_demo.claw_lane += dir * 0.24;
        if closed {
            self.attract_demo.claw_lane = self.attract_demo.claw_lane.rem_euclid(n_lanes as f32);
        } else {
            self.attract_demo.claw_lane = self
                .attract_demo
                .claw_lane
                .clamp(0.0, (n_lanes - 1) as f32);
        }

        let claw_lane_i = if closed {
            (self.attract_demo.claw_lane.round() as i32).rem_euclid(n_i)
        } else {
            (self.attract_demo.claw_lane.round() as i32).clamp(0, n_i - 1)
        };

        if self.attract_demo.fire_cd > 0 {
            self.attract_demo.fire_cd -= 1;
        }
        let enemy_in_lane = self
            .attract_demo
            .enemies
            .iter()
            .any(|e| e.active && e.lane.round() as i32 == claw_lane_i);
        if self.attract_demo.fire_cd == 0
            && (enemy_in_lane || (self.frame_count % 22 == 0))
            && self.attract_demo.shots.len() < MAX_SHOTS
        {
            self.attract_demo.shots.push(PlayerShot {
                lane: claw_lane_i,
                depth: RIM_DEPTH - 0.35,
                active: true,
            });
            self.attract_demo.fire_cd = 7;
        }

        for s in &mut self.attract_demo.shots {
            s.depth -= 0.78;
            if s.depth < 0.0 {
                s.active = false;
            }
        }

        let rot_angle = (self.frame_count as f32 * 0.011).sin() * 0.35;
        let mut splits = Vec::new();
        for e in &mut self.attract_demo.enemies {
            if !e.active {
                continue;
            }
            e.depth += 0.075;
            if e.kind == EnemyKind::Spiker {
                let sl = e.lane.round() as i32;
                let d = e.depth.min(RIM_DEPTH - 1.0);
                if let Some(sp) = self
                    .attract_demo
                    .spikes
                    .iter_mut()
                    .find(|sp| sp.lane.round() as i32 == sl)
                {
                    if d > sp.max_depth {
                        sp.max_depth = d;
                    }
                } else {
                    self.attract_demo.spikes.push(Spike {
                        lane: sl as f32,
                        max_depth: d,
                    });
                }
            }
            if e.depth >= RIM_DEPTH - 0.5 {
                e.active = false;
            } else if matches!(e.kind, EnemyKind::Flipper | EnemyKind::Pulsar) {
                e.flip_timer -= 1;
                if e.flip_timer <= 0 {
                    let step = if (e.move_timer & 1) == 0 { 1 } else { -1 };
                    let mut nl = e.lane.round() as i32 + step;
                    nl = if closed {
                        nl.rem_euclid(n_i)
                    } else {
                        nl.clamp(0, n_i - 1)
                    };
                    e.lane = nl as f32;
                    e.flip_timer = 44;
                    e.move_timer += 1;
                }
            }
        }

        for s in &mut self.attract_demo.shots {
            if !s.active {
                continue;
            }
            for e in &mut self.attract_demo.enemies {
                if e.active && e.lane.round() as i32 == s.lane && (e.depth - s.depth).abs() <= 1.25 {
                    e.active = false;
                    s.active = false;
                    if e.kind == EnemyKind::Tanker {
                        splits.push((s.lane, e.depth));
                    }
                    let (ex, ey, _) = lane_depth_screen_pos_rotated(def, s.lane, e.depth, 1.0, rot_angle);
                    self.attract_demo.explosions.push(Explosion {
                        x: ex,
                        y: ey,
                        color: enemy_color(e.kind),
                        timer: 16,
                    });
                    break;
                }
            }
            if s.active {
                for sp in &mut self.attract_demo.spikes {
                    if sp.lane.round() as i32 == s.lane && s.depth <= sp.max_depth {
                        sp.max_depth -= 2.2;
                        s.active = false;
                        break;
                    }
                }
            }
        }

        for (bl, d) in splits {
            for off in [-1, 1] {
                let nl = if closed {
                    (bl + off).rem_euclid(n_i)
                } else {
                    (bl + off).clamp(0, n_i - 1)
                };
                self.attract_demo.enemies.push(Enemy {
                    kind: EnemyKind::Flipper,
                    lane: nl as f32,
                    depth: d,
                    move_timer: 1,
                    flip_timer: 28,
                    active: true,
                });
            }
        }

        self.attract_demo.enemies.retain(|e| e.active);
        self.attract_demo.shots.retain(|s| s.active);
        self.attract_demo.spikes.retain(|sp| sp.max_depth > 0.5);
        for ex in &mut self.attract_demo.explosions {
            ex.timer = ex.timer.saturating_sub(1);
        }
        self.attract_demo.explosions.retain(|ex| ex.timer > 0);
    }

    fn update_high_score_entry(&mut self, inputs: &GameInputs) {
        if self.hs_cooldown > 0 {
            self.hs_cooldown -= 1;
            return;
        }
        let fire_edge = inputs.fire && !self.prev_inputs.fire;
        if inputs.rotate_right {
            let ch = &mut self.hs_initials[self.hs_cursor];
            *ch = if *ch == 'Z' { 'A' } else { ((*ch as u8) + 1) as char };
            self.hs_cooldown = 7;
        } else if inputs.rotate_left {
            let ch = &mut self.hs_initials[self.hs_cursor];
            *ch = if *ch == 'A' { 'Z' } else { ((*ch as u8) - 1) as char };
            self.hs_cooldown = 7;
        } else if fire_edge {
            if self.hs_cursor < 2 {
                self.hs_cursor += 1;
                self.hs_cooldown = 10;
            } else {
                let p = &self.players[self.active_player];
                self.high_scores.push(HighScoreEntry {
                    initials: self.hs_initials,
                    score: p.score,
                    level: p.level,
                });
                self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
                self.high_scores.truncate(5);
                if let Some(top) = self.high_scores.first() {
                    self.high_score = self.high_score.max(top.score);
                }
                self.mode = GameMode::GameOver;
                self.state_timer = 110;
            }
        }
    }

    // ==================== COLOR-QUADRASCAN VECTOR RENDERER ====================

    #[inline]
    fn plot_beam(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x < 0 || x >= SCREEN_WIDTH as i32 || y < 0 || y >= SCREEN_HEIGHT as i32 {
            return;
        }
        let idx = (y as usize * SCREEN_WIDTH + x as usize) * 4;
        self.beam_rgba[idx] = self.beam_rgba[idx].max(rgb[0]);
        self.beam_rgba[idx + 1] = self.beam_rgba[idx + 1].max(rgb[1]);
        self.beam_rgba[idx + 2] = self.beam_rgba[idx + 2].max(rgb[2]);
        self.beam_rgba[idx + 3] = 255;
    }

    fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: [u8; 3]) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let steps = dx.abs().max(dy.abs()).ceil() as i32;
        if steps <= 0 {
            self.plot_beam(x0.round() as i32, y0.round() as i32, rgb);
            return;
        }
        let inv = 1.0 / (steps as f32);
        let halo = [rgb[0] / 3, rgb[1] / 3, rgb[2] / 3];
        for i in 0..=steps {
            let t = i as f32 * inv;
            let px = (x0 + dx * t).round() as i32;
            let py = (y0 + dy * t).round() as i32;
            self.plot_beam(px, py, rgb);
            self.plot_beam(px + 1, py, halo);
            self.plot_beam(px, py + 1, halo);
        }
    }

    fn draw_segs_transformed(
        &mut self,
        segs: &[VecSeg],
        cx: f32,
        cy: f32,
        angle: f32,
        scale: f32,
        rgb: [u8; 3],
    ) {
        let (s, c) = angle.sin_cos();
        for seg in segs {
            if seg.z == 0 {
                continue;
            }
            let x0 = seg.x0 as f32 * scale;
            let y0 = seg.y0 as f32 * scale;
            let x1 = seg.x1 as f32 * scale;
            let y1 = seg.y1 as f32 * scale;
            let rx0 = cx + x0 * c - y0 * s;
            let ry0 = cy + x0 * s + y0 * c;
            let rx1 = cx + x1 * c - y1 * s;
            let ry1 = cy + x1 * s + y1 * c;
            let br = (seg.z as u16).clamp(8, 15);
            let col = [
                ((rgb[0] as u16 * br) / 15) as u8,
                ((rgb[1] as u16 * br) / 15) as u8,
                ((rgb[2] as u16 * br) / 15) as u8,
            ];
            self.draw_line(rx0, ry0, rx1, ry1, col);
        }
    }

    fn draw_vector_text(&mut self, x: f32, y: f32, text: &str, scale: f32, rgb: [u8; 3]) {
        let adv = FONT_CHAR_ADVANCE as f32 * scale;
        for (i, ch) in text.chars().enumerate() {
            let bx = x + (i as f32) * adv;
            for seg in char_to_glyph(ch) {
                let x0 = bx + seg.x0 as f32 * scale;
                let y0 = y + (12.0 - seg.y0 as f32) * scale;
                let x1 = bx + seg.x1 as f32 * scale;
                let y1 = y + (12.0 - seg.y1 as f32) * scale;
                self.draw_line(x0, y0, x1, y1, rgb);
            }
        }
    }

    fn draw_vector_text_centered(&mut self, y: f32, text: &str, scale: f32, rgb: [u8; 3]) {
        let w = (text.chars().count() as f32) * (FONT_CHAR_ADVANCE as f32 * scale);
        self.draw_vector_text((SCREEN_WIDTH as f32 - w) * 0.5, y, text, scale, rgb);
    }

    pub fn render(&mut self) {
        self.beam_rgba.fill(0);

        self.render_hud();

        match self.mode {
            GameMode::Attract => {
                self.render_attract();
            }
            GameMode::WaveSelect => {
                self.render_wave_select();
            }
            GameMode::HighScoreEntry => {
                self.render_tube(0.0);
                self.render_high_score_entry();
            }
            GameMode::GameOver => {
                self.render_tube(0.0);
                self.draw_vector_text_centered(290.0, "GAME OVER", 2.6, [255, 64, 64]);
            }
            _ => {
                let zoom = if self.mode == GameMode::LevelClear {
                    self.warp_progress * 1.65
                } else {
                    0.0
                };
                self.render_tube(zoom);
                self.render_spikes(zoom);
                self.render_enemies_and_shots(zoom);
                if self.mode != GameMode::PlayerDeath {
                    self.render_claw(zoom);
                }
                self.render_explosions();
            }
        }

        // Offload RGB Color-Quadrascan phosphor persistence + 9-tap bloom + CRT tonemapping to Metal GPU!
        self.gpu.process_frame(
            SCREEN_WIDTH,
            SCREEN_HEIGHT,
            &self.beam_rgba,
            &mut self.phosphor_rgba,
            &mut self.framebuffer,
            0.52,
            0.85,
        );
    }

    fn render_hud(&mut self) {
        let green = [80, 255, 110];
        let yellow = [255, 236, 56];
        let cyan = [64, 235, 255];

        self.draw_vector_text(44.0, 20.0, &format!("{:06}", self.players[0].score), 1.8, green);
        let p1_lives = self.players[0].lives.clamp(0, 6);
        for i in 0..p1_lives {
            self.draw_segs_transformed(
                CLAW_SEGS,
                58.0 + (i as f32) * 26.0,
                56.0,
                0.0,
                0.45,
                yellow,
            );
        }

        self.draw_vector_text_centered(20.0, &format!("HIGH {:06}", self.high_score), 1.45, cyan);
        if !matches!(self.mode, GameMode::Attract | GameMode::WaveSelect) {
            self.draw_vector_text_centered(
                46.0,
                &format!("LEVEL {:02}", self.level),
                1.3,
                yellow,
            );
        }

        if self.two_player || self.players[1].score > 0 {
            self.draw_vector_text(
                SCREEN_WIDTH as f32 - 180.0,
                20.0,
                &format!("{:06}", self.players[1].score),
                1.8,
                green,
            );
        }
    }

    fn tube_color(&self) -> [u8; 3] {
        if self.zap_flash_timer > 0 && (self.zap_flash_timer % 2 == 0) {
            return [255, 255, 255];
        }
        let tier = ((self.level.saturating_sub(1)) / 16) % 5;
        match tier {
            0 => [56, 128, 255],  // Tier 1 (1..16): Electric Blue
            1 => [255, 56, 72],   // Tier 2 (17..32): Crimson Red
            2 => [255, 224, 48],  // Tier 3 (33..48): Vivid Yellow
            3 => [56, 244, 248],  // Tier 4 (49..64): Neon Cyan
            _ => [72, 255, 112],  // Tier 5 (65+): Emerald Green
        }
    }

    fn render_tube(&mut self, zoom: f32) {
        let def = tube_def_for_level(self.level);
        let base_col = self.tube_color();
        let pit_col = [base_col[0] / 2 + 20, base_col[1] / 2 + 20, base_col[2] / 2 + 20];
        let cur_lane = self.current_lane_idx() as usize;
        let vcount = def.vertices.len();
        let n_lanes = def.lane_count();

        let zoom_scale = 1.0 + zoom;

        for lane in 0..n_lanes {
            let i0 = lane;
            let i1 = (lane + 1) % vcount;
            let (rx0, ry0) = project_tube_vertex(def, i0, RIM_DEPTH, zoom_scale);
            let (rx1, ry1) = project_tube_vertex(def, i1, RIM_DEPTH, zoom_scale);
            let (px0, py0) = project_tube_vertex(def, i0, 0.0, zoom_scale);
            let (px1, py1) = project_tube_vertex(def, i1, 0.0, zoom_scale);

            let active = lane == cur_lane && self.mode == GameMode::Playing;
            let pulsar_lane = self.pulsar_energized
                && self.enemies.iter().any(|e| {
                    e.active && e.kind == EnemyKind::Pulsar && e.lane.round() as usize == lane
                });

            let seg_col = if pulsar_lane {
                [255, 255, 255]
            } else if active {
                [255, 236, 48]
            } else {
                base_col
            };

            // Outer rim segment, inner pit segment, and spoke lines
            self.draw_line(rx0, ry0, rx1, ry1, seg_col);
            self.draw_line(px0, py0, px1, py1, pit_col);
            self.draw_line(rx0, ry0, px0, py0, seg_col);
            if !def.closed && lane + 1 == n_lanes {
                self.draw_line(rx1, ry1, px1, py1, seg_col);
            }
        }
    }

    fn render_spikes(&mut self, zoom: f32) {
        let def = tube_def_for_level(self.level);
        let zoom_scale = 1.0 + zoom;
        let spikes = self.spikes.clone();
        for sp in &spikes {
            let lane = sp.lane.round() as i32;
            let (x0, y0, _) = lane_depth_screen_pos_zoomed(def, lane, 0.0, zoom_scale);
            let (x1, y1, _) = lane_depth_screen_pos_zoomed(def, lane, sp.max_depth, zoom_scale);
            self.draw_line(x0, y0, x1, y1, [48, 255, 96]);
            // Bright white tip hazard dot!
            self.draw_line(x1 - 2.0, y1 - 2.0, x1 + 2.0, y1 + 2.0, [255, 255, 255]);
        }
    }

    fn render_claw(&mut self, zoom: f32) {
        let def = tube_def_for_level(self.level);
        let zoom_scale = 1.0 + zoom;
        let claw_depth = if self.mode == GameMode::LevelClear {
            RIM_DEPTH * (1.0 - self.warp_progress)
        } else {
            RIM_DEPTH
        };
        let lane = self.current_lane_idx();
        let (cx, cy, angle) = lane_depth_screen_pos_zoomed(def, lane, claw_depth, zoom_scale);
        let sc = (0.30 + 0.70 * (claw_depth / RIM_DEPTH)) * 0.92;
        self.draw_segs_transformed(CLAW_SEGS, cx, cy, angle, sc, [255, 236, 44]);
    }

    fn render_enemies_and_shots(&mut self, zoom: f32) {
        let def = tube_def_for_level(self.level);
        let zoom_scale = 1.0 + zoom;
        let spin = (self.frame_count as f32) * 0.16;

        let shots = self.shots.clone();
        for s in &shots {
            let (sx, sy, _) = lane_depth_screen_pos_zoomed(def, s.lane, s.depth, zoom_scale);
            let sc = 0.35 + 0.75 * (s.depth / RIM_DEPTH);
            self.draw_segs_transformed(PLAYER_SHOT_SEGS, sx, sy, spin, sc, [255, 248, 88]);
        }

        let pulses = self.pulses.clone();
        for p in &pulses {
            let (px, py, _) = lane_depth_screen_pos_zoomed(def, p.lane, p.depth, zoom_scale);
            let sc = 0.35 + 0.75 * (p.depth / RIM_DEPTH);
            self.draw_segs_transformed(ENEMY_SHOT_SEGS, px, py, -spin, sc, [255, 255, 255]);
        }

        let enemies = self.enemies.clone();
        for e in &enemies {
            if !e.active {
                continue;
            }
            let lane = e.lane.round() as i32;
            let (ex, ey, angle) = lane_depth_screen_pos_zoomed(def, lane, e.depth, zoom_scale);
            let sc = (0.24 + 0.76 * (e.depth / RIM_DEPTH)) * 0.90;
            let col = enemy_color(e.kind);
            let (segs, rot) = match e.kind {
                EnemyKind::Flipper => (FLIPPER_SEGS, angle),
                EnemyKind::Tanker => (TANKER_SEGS, angle + spin * 0.3),
                EnemyKind::Spiker => (SPIKER_SEGS, spin * 1.3),
                EnemyKind::Pulsar => (
                    PULSAR_SEGS,
                    angle,
                ),
                EnemyKind::Fuseball => (FUSEBALL_SEGS, spin * 2.1),
            };
            self.draw_segs_transformed(segs, ex, ey, rot, sc, col);
        }
    }

    fn render_explosions(&mut self) {
        let exps = self.explosions.clone();
        for ex in &exps {
            let stage = (3usize).saturating_sub((ex.timer as usize / 5).min(3));
            for &(ox, oy) in &SHRAPNEL_FRAMES[stage] {
                self.draw_line(
                    ex.x + ox as f32 * 0.85,
                    ex.y + oy as f32 * 0.85,
                    ex.x + ox as f32,
                    ex.y + oy as f32,
                    ex.color,
                );
            }
        }
    }

    fn render_attract(&mut self) {
        // Authentic 3-stage Atari Tempest Attract Mode (strictly zero company/copyright/year):
        // Stage 0 (0..360):   3D zooming neon vector "TEMPEST" logo emerging from rotating 3D web tube
        // Stage 1 (360..720): Live animated AI gameplay demo on rotating 3D webs
        // Stage 2 (720..1080): High Score table + Enemy Scoring showcase
        let stage = (self.frame_count / 360) % 3;
        let stage_t = (self.frame_count % 360) as f32;

        let yellow = [255, 232, 48];
        let green = [72, 255, 112];
        let cyan = [64, 240, 255];

        match stage {
            0 => self.render_attract_logo_zoom(stage_t),
            1 => self.render_attract_live_demo(),
            _ => self.render_attract_scores_and_enemies(),
        }

        if (self.frame_count / 24) % 2 == 0 {
            let prompt = if self.free_play || self.credits > 0 {
                "PRESS 1P OR 2P START"
            } else {
                "INSERT COIN"
            };
            self.draw_vector_text_centered(568.0, prompt, 1.45, yellow);
        }

        let bottom = if self.free_play {
            "FREE PLAY   ROTATE FOR WAVE SELECT".to_string()
        } else if self.credits > 0 {
            format!("CREDITS {:02}   ROTATE FOR WAVE SELECT", self.credits)
        } else {
            "1 COIN 1 PLAY".to_string()
        };
        self.draw_vector_text_centered(600.0, &bottom, 1.15, if self.free_play { green } else { cyan });
    }

    fn render_attract_logo_zoom(&mut self, stage_t: f32) {
        // Rotating 3D vector web tube behind the zooming logo
        let tube_lvl = (((self.frame_count / 1080) * 3) % 16 + 1) as u32;
        let def = tube_def_for_level(tube_lvl);
        let rot = self.frame_count as f32 * 0.014;
        let zoom = 1.0 + (stage_t * 0.035).sin() * 0.08;
        self.draw_rotated_tube(def, zoom, rot, [48, 120, 255], [28, 68, 165], None);

        // 3D zooming neon vector "TEMPEST" logo emerging from the deep pit
        let zoom_u = (stage_t / 110.0).min(1.0);
        let ease = 1.0 - (1.0 - zoom_u).powi(3);
        let front_scale = 0.45 + 4.15 * ease;

        // Multi-layer 3D perspective depth trails behind the front logo
        const TRAIL_COLORS: [[u8; 3]; 5] = [
            [40, 88, 220],
            [56, 200, 255],
            [220, 64, 255],
            [255, 64, 72],
            [255, 236, 48],
        ];
        for (i, &col) in TRAIL_COLORS.iter().enumerate() {
            let frac = (i as f32 + 1.0) / TRAIL_COLORS.len() as f32;
            let sc = (front_scale * (0.42 + 0.58 * frac)).max(0.25);
            let y = 310.0 - 6.0 * sc + (4 - i) as f32 * (5.5 * ease);
            self.draw_vector_text_centered(y, "TEMPEST", sc, col);
        }
    }

    fn render_attract_live_demo(&mut self) {
        let def = tube_def_for_level(self.attract_demo.level);
        let rot = (self.frame_count as f32 * 0.011).sin() * 0.35;
        let n_i = def.lane_count().max(1) as i32;
        let cur_lane = if def.closed {
            (self.attract_demo.claw_lane.round() as i32).rem_euclid(n_i)
        } else {
            (self.attract_demo.claw_lane.round() as i32).clamp(0, n_i - 1)
        };

        self.draw_rotated_tube(
            def,
            0.96,
            rot,
            [56, 136, 255],
            [36, 86, 190],
            Some(cur_lane as usize),
        );

        let spikes = self.attract_demo.spikes.clone();
        for sp in &spikes {
            let l = sp.lane.round() as i32;
            let (x0, y0, _) = lane_depth_screen_pos_rotated(def, l, 0.0, 0.96, rot);
            let (x1, y1, _) = lane_depth_screen_pos_rotated(def, l, sp.max_depth, 0.96, rot);
            self.draw_line(x0, y0, x1, y1, [48, 255, 96]);
            self.draw_line(x1 - 2.0, y1 - 2.0, x1 + 2.0, y1 + 2.0, [255, 255, 255]);
        }

        let spin = (self.frame_count as f32) * 0.16;
        let shots = self.attract_demo.shots.clone();
        for s in &shots {
            let (sx, sy, _) = lane_depth_screen_pos_rotated(def, s.lane, s.depth, 0.96, rot);
            let sc = 0.35 + 0.72 * (s.depth / RIM_DEPTH);
            self.draw_segs_transformed(PLAYER_SHOT_SEGS, sx, sy, spin, sc, [255, 248, 88]);
        }

        let enemies = self.attract_demo.enemies.clone();
        for e in &enemies {
            if !e.active {
                continue;
            }
            let l = e.lane.round() as i32;
            let (ex, ey, ang) = lane_depth_screen_pos_rotated(def, l, e.depth, 0.96, rot);
            let sc = (0.24 + 0.74 * (e.depth / RIM_DEPTH)) * 0.88;
            let col = enemy_color(e.kind);
            let (segs, r) = match e.kind {
                EnemyKind::Flipper => (FLIPPER_SEGS, ang),
                EnemyKind::Tanker => (TANKER_SEGS, ang + spin * 0.3),
                EnemyKind::Spiker => (SPIKER_SEGS, spin * 1.3),
                EnemyKind::Pulsar => (PULSAR_SEGS, ang),
                EnemyKind::Fuseball => (FUSEBALL_SEGS, spin * 2.1),
            };
            self.draw_segs_transformed(segs, ex, ey, r, sc, col);
        }

        let (cx, cy, cang) = lane_depth_screen_pos_rotated(def, cur_lane, RIM_DEPTH, 0.96, rot);
        self.draw_segs_transformed(CLAW_SEGS, cx, cy, cang, 0.88, [255, 236, 44]);

        let exps = self.attract_demo.explosions.clone();
        for ex in &exps {
            let stage = (3usize).saturating_sub((ex.timer as usize / 5).min(3));
            for &(ox, oy) in &SHRAPNEL_FRAMES[stage] {
                self.draw_line(
                    ex.x + ox as f32 * 0.85,
                    ex.y + oy as f32 * 0.85,
                    ex.x + ox as f32,
                    ex.y + oy as f32,
                    ex.color,
                );
            }
        }

        self.draw_vector_text_centered(
            54.0,
            &format!("DEMO PLAY  -  {}", def.name),
            1.35,
            [64, 240, 255],
        );
    }

    fn render_attract_scores_and_enemies(&mut self) {
        let yellow = [255, 232, 48];
        let cyan = [64, 240, 255];
        let magenta = [240, 88, 255];
        let spin = (self.frame_count as f32) * 0.08;

        // Subtle rotating background web
        let def = tube_def_for_level(6);
        let rot = self.frame_count as f32 * 0.008;
        self.draw_rotated_tube(def, 1.05, rot, [24, 52, 118], [16, 34, 78], None);

        // Top 5 High Scores
        self.draw_vector_text_centered(76.0, "HIGH SCORES", 1.75, cyan);
        let entries: Vec<(String, u32, u32)> = self
            .high_scores
            .iter()
            .take(5)
            .map(|e| (e.initials.iter().collect(), e.score, e.level))
            .collect();
        for (i, (init, sc, lv)) in entries.iter().enumerate() {
            let line = format!("{}. {}  {:>6}  L{:02}", i + 1, init, sc, lv);
            self.draw_vector_text_centered(
                114.0 + (i as f32) * 26.0,
                &line,
                1.35,
                if i == 0 { yellow } else { magenta },
            );
        }

        // Enemy Scoring Showcase with spinning vector wireframes
        self.draw_vector_text_centered(270.0, "ENEMY SCORING", 1.65, yellow);
        let showcase: [(&[VecSeg], &str, [u8; 3], f32); 5] = [
            (FLIPPER_SEGS, "FLIPPER      150", enemy_color(EnemyKind::Flipper), 0.0),
            (TANKER_SEGS, "TANKER       100", enemy_color(EnemyKind::Tanker), spin * 0.5),
            (SPIKER_SEGS, "SPIKER        50", enemy_color(EnemyKind::Spiker), spin * 1.2),
            (PULSAR_SEGS, "PULSAR       200", enemy_color(EnemyKind::Pulsar), 0.0),
            (FUSEBALL_SEGS, "FUSEBALL 250-750", enemy_color(EnemyKind::Fuseball), spin * 1.8),
        ];
        for (idx, &(segs, label, col, ang)) in showcase.iter().enumerate() {
            let row_y = 316.0 + (idx as f32) * 44.0;
            self.draw_segs_transformed(segs, 212.0, row_y + 8.0, ang, 0.72, col);
            self.draw_vector_text(256.0, row_y, label, 1.4, col);
        }
    }

    fn render_wave_select(&mut self) {
        let yellow = [255, 232, 48];
        let cyan = [64, 240, 255];
        let green = [72, 255, 112];
        let chosen_lvl = WAVE_SELECT_LEVELS[self.wave_select_idx];
        let bonus = wave_start_bonus(chosen_lvl);
        let def = tube_def_for_level(chosen_lvl);
        let rot = self.frame_count as f32 * 0.012;

        self.draw_vector_text_centered(72.0, "SELECT STARTING WAVE", 1.85, yellow);
        self.draw_rotated_tube(def, 0.72, rot, [56, 150, 255], [32, 82, 185], None);

        self.draw_vector_text_centered(
            446.0,
            &format!("LEVEL {:02}  -  {}", chosen_lvl, def.name),
            1.6,
            cyan,
        );
        self.draw_vector_text_centered(
            482.0,
            &format!("BONUS {:05} PTS", bonus),
            1.45,
            green,
        );

        // Draw selectable wave strip
        let strip_y = 528.0;
        for (i, &lv) in WAVE_SELECT_LEVELS.iter().enumerate() {
            let x = 114.0 + i as f32 * 70.0;
            let col = if i == self.wave_select_idx {
                yellow
            } else {
                [90, 120, 180]
            };
            self.draw_vector_text(x, strip_y, &format!("{:02}", lv), 1.35, col);
        }

        if (self.frame_count / 20) % 2 == 0 {
            self.draw_vector_text_centered(
                576.0,
                "ROTATE TO CHOOSE  -  FIRE OR START TO PLAY",
                1.15,
                yellow,
            );
        }
    }

    fn draw_rotated_tube(
        &mut self,
        def: &TubeShapeDef,
        zoom_scale: f32,
        rot_angle: f32,
        base_col: [u8; 3],
        pit_col: [u8; 3],
        highlight_lane: Option<usize>,
    ) {
        let vcount = def.vertices.len();
        let n_lanes = def.lane_count();
        for lane in 0..n_lanes {
            let i0 = lane;
            let i1 = (lane + 1) % vcount;
            let (rx0, ry0) = project_tube_vertex_rotated(def, i0, RIM_DEPTH, zoom_scale, rot_angle);
            let (rx1, ry1) = project_tube_vertex_rotated(def, i1, RIM_DEPTH, zoom_scale, rot_angle);
            let (px0, py0) = project_tube_vertex_rotated(def, i0, 0.0, zoom_scale, rot_angle);
            let (px1, py1) = project_tube_vertex_rotated(def, i1, 0.0, zoom_scale, rot_angle);
            let seg_col = if highlight_lane == Some(lane) {
                [255, 236, 48]
            } else {
                base_col
            };
            self.draw_line(rx0, ry0, rx1, ry1, seg_col);
            self.draw_line(px0, py0, px1, py1, pit_col);
            self.draw_line(rx0, ry0, px0, py0, seg_col);
            if !def.closed && lane + 1 == n_lanes {
                self.draw_line(rx1, ry1, px1, py1, seg_col);
            }
        }
    }

    fn render_high_score_entry(&mut self) {
        let yellow = [255, 236, 48];
        let cyan = [64, 240, 255];
        self.draw_vector_text_centered(180.0, "NEW HIGH SCORE!", 2.0, yellow);
        self.draw_vector_text_centered(226.0, "ROTATE TO SELECT - FIRE TO LOCK", 1.2, cyan);
        let base_x = SCREEN_WIDTH as f32 * 0.5 - 66.0;
        for i in 0..3 {
            let col = if i == self.hs_cursor {
                [255, 80, 80]
            } else {
                [255, 255, 255]
            };
            self.draw_vector_text(
                base_x + (i as f32) * 48.0,
                280.0,
                &self.hs_initials[i].to_string(),
                2.8,
                col,
            );
        }
    }
}

impl Default for TempestGame {
    fn default() -> Self {
        Self::new(true)
    }
}

fn enemy_color(kind: EnemyKind) -> [u8; 3] {
    match kind {
        EnemyKind::Flipper => [255, 56, 64],
        EnemyKind::Tanker => [236, 68, 255],
        EnemyKind::Spiker => [56, 255, 96],
        EnemyKind::Pulsar => [64, 248, 255],
        EnemyKind::Fuseball => [255, 212, 56],
    }
}

fn wave_start_bonus(level: u32) -> u32 {
    match level {
        1 => 0,
        3 => 6_000,
        5 => 16_000,
        7 => 32_000,
        9 => 56_000,
        11 => 70_000,
        13 => 90_000,
        _ => level.saturating_sub(1) * 8_000,
    }
}

fn project_tube_vertex(def: &TubeShapeDef, v_idx: usize, depth: f32, zoom_scale: f32) -> (f32, f32) {
    project_tube_vertex_rotated(def, v_idx, depth, zoom_scale, 0.0)
}

fn project_tube_vertex_rotated(
    def: &TubeShapeDef,
    v_idx: usize,
    depth: f32,
    zoom_scale: f32,
    rot_angle: f32,
) -> (f32, f32) {
    let (vx0, vy0) = def.vertices[v_idx % def.vertices.len()];
    let (s, c) = rot_angle.sin_cos();
    let vx = vx0 * c - vy0 * s;
    let vy = vx0 * s + vy0 * c;
    let cx = SCREEN_WIDTH as f32 * 0.5;
    let cy = SCREEN_HEIGHT as f32 * 0.53;
    let rim_r = 232.0 * zoom_scale;
    // Perspective interpolation between far pit (depth=0) and outer rim (depth=15)
    let u = (depth / RIM_DEPTH).clamp(0.0, 1.15);
    let persp = def.pit_scale + (1.0 - def.pit_scale) * u.powf(1.35);
    let ox = def.pit_offset.0 * (1.0 - u) * rim_r;
    let oy = def.pit_offset.1 * (1.0 - u) * rim_r;
    (cx + ox + vx * rim_r * persp, cy + oy + vy * rim_r * persp)
}

fn lane_depth_screen_pos(def: &TubeShapeDef, lane: i32, depth: f32) -> (f32, f32, f32) {
    lane_depth_screen_pos_zoomed(def, lane, depth, 1.0)
}

fn lane_depth_screen_pos_zoomed(
    def: &TubeShapeDef,
    lane: i32,
    depth: f32,
    zoom_scale: f32,
) -> (f32, f32, f32) {
    lane_depth_screen_pos_rotated(def, lane, depth, zoom_scale, 0.0)
}

fn lane_depth_screen_pos_rotated(
    def: &TubeShapeDef,
    lane: i32,
    depth: f32,
    zoom_scale: f32,
    rot_angle: f32,
) -> (f32, f32, f32) {
    let n = def.lane_count().max(1) as i32;
    let l = if def.closed {
        lane.rem_euclid(n) as usize
    } else {
        lane.clamp(0, n - 1) as usize
    };
    let i0 = l;
    let i1 = (l + 1) % def.vertices.len();
    let (x0, y0) = project_tube_vertex_rotated(def, i0, depth, zoom_scale, rot_angle);
    let (x1, y1) = project_tube_vertex_rotated(def, i1, depth, zoom_scale, rot_angle);
    let mx = (x0 + x1) * 0.5;
    let my = (y0 + y1) * 0.5;
    // Orient inward toward tube center
    let (px0, py0) = project_tube_vertex_rotated(def, i0, 0.0, zoom_scale, rot_angle);
    let (px1, py1) = project_tube_vertex_rotated(def, i1, 0.0, zoom_scale, rot_angle);
    let in_x = (px0 + px1) * 0.5 - mx;
    let in_y = (py0 + py1) * 0.5 - my;
    let mut angle = (y1 - y0).atan2(x1 - x0);
    // Ensure normal (+Y in local Claw coords) faces inward toward pit!
    let nx = -angle.sin();
    let ny = angle.cos();
    if nx * in_x + ny * in_y < 0.0 {
        angle += std::f32::consts::PI;
    }
    (mx, my, angle)
}
