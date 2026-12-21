#![allow(dead_code, unused_imports, clippy::all)]
//! Complete native Rust clone of Namco Galaga (1981).
//! Implements 224x288 arcade graphics, multi-layer twinkling starfield, 5-wave entrances,
//! formation breathing, enemy attack AI, Boss tractor beam capture & Dual Fighter rescue,
//! Challenging Stages with 10,000-pt PERFECT bonus, 1P/2P alternating play, and High Score Name Entry.

use crate::galaga_ref::assets::{
    char_to_tile, BADGE_TILES, BEAM_TILES, FONT_TILES, MASTER_PALETTE, PAL_BEE, PAL_BOSS_BLUE,
    PAL_BOSS_GREEN, PAL_BULLET, PAL_BUTTERFLY, PAL_CAPTURED_FIGHTER, PAL_ENEMY_EXP,
    PAL_EXPLOSION, PAL_FIGHTER, PAL_MISSILE, PAL_SCORE, SPRITES, SPRITE_PALETTES,
    SPR_BEE_BASE, SPR_BOSS_BASE, SPR_BUTTERFLY_BASE, SPR_DRAGONFLY_BASE, SPR_ENEMY_BULLET,
    SPR_ENEMY_EXP_FRAMES, SPR_ENTERPRISE_BASE, SPR_FIGHTER_BASE, SPR_GALAXIAN_BASE,
    SPR_MOSQUITO_BASE, SPR_PLAYER_EXP_BASE, SPR_PLAYER_MISSILE, SPR_SCORPION_BASE,
    SPR_SCORE_1000, SPR_SCORE_150, SPR_SCORE_1500, SPR_SCORE_2000, SPR_SCORE_400,
    SPR_SCORE_500, SPR_SCORE_800, SPR_SHUTTLE, SPR_UFO_BASE, TILE_PAL_BEAM, TILE_PAL_CYAN,
    TILE_PAL_FLAG_LARGE, TILE_PAL_FLAG_SMALL, TILE_PAL_LIFE, TILE_PAL_RED, TILE_PAL_WHITE,
    TILE_PAL_YELLOW,
};
use crate::galaga_ref::audio::{GalagaAudio, MusicKind, SfxKind};

pub const SCREEN_WIDTH: usize = 224;
pub const SCREEN_HEIGHT: usize = 288;

const PLAYER_Y: f32 = 256.0;
const PLAYER_MIN_X: f32 = 16.0;
const PLAYER_MAX_X: f32 = 208.0;
const PLAYER_SPEED: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub left: bool,
    pub right: bool,
    pub fire: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_fire: bool,
    pub start1: bool,
    pub start2: bool,
    pub coin1: bool,
    pub coin2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Attract,
    StageIntro,
    Playing,
    PlayerDead,
    CaptureSpin,
    ChallengeResults,
    GameOverResults,
    NameEntry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Bee,
    Butterfly,
    Boss,
    CapturedFighter,
    Scorpion,
    Dragonfly,
    Galaxian,
    Enterprise,
    Mosquito,
    Ufo,
    Shuttle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyState {
    WaitingEntry,
    Entering,
    InFormation,
    Diving,
    BeamDescent,
    BeamFiring,
    BeamRetract,
    Returning,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub id: usize,
    pub kind: EnemyKind,
    pub hp: u8,
    pub state: EnemyState,
    pub wave_idx: usize,
    pub wave_order: usize,
    pub entry_delay: u16,
    pub slot_col: usize,
    pub slot_row: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub angle_deg: f32,
    pub t: f32,
    pub path_kind: u8,
    pub state_timer: u16,
    pub boss_id: Option<usize>,
    pub shots_left: u8,
    pub score_escort_count: u8,
    pub can_split: bool,
    pub split_child: bool,
    pub alive: bool,
}

#[derive(Clone, Debug)]
pub struct Missile {
    pub x: f32,
    pub y: f32,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct EnemyBullet {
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
pub struct ScorePopup {
    pub x: f32,
    pub y: f32,
    pub sprite_idx: usize,
    pub timer: u16,
}

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub score: u32,
}

#[derive(Clone, Debug)]
pub struct PlayerProgress {
    pub score: u32,
    pub next_extra_life: u32,
    pub lives: u8,
    pub stage: u16,
    pub dual_fighter: bool,
    pub shots_fired: u32,
    pub hits_landed: u32,
    pub captured_boss_slot: Option<(usize, usize)>,
}

impl PlayerProgress {
    fn new(starting_lives: u8) -> Self {
        Self {
            score: 0,
            next_extra_life: 20_000,
            lives: starting_lives,
            stage: 1,
            dual_fighter: false,
            shots_fired: 0,
            hits_landed: 0,
            captured_boss_slot: None,
        }
    }
}

#[derive(Clone, Copy)]
struct Star {
    x: u16,
    y: u16,
    color: [u8; 3],
    bank: u8,
}

pub struct GalagaGame {
    pub mode: GameMode,
    pub free_play: bool,
    pub credits: u8,
    pub two_player_game: bool,
    pub active_player: usize, // 0 or 1
    pub players: [PlayerProgress; 2],
    pub high_score: u32,
    pub leaderboard: Vec<HighScoreEntry>,

    pub player_x: f32,
    pub player_visible: bool,
    pub rescue_fighter_active: bool,
    pub rescue_x: f32,
    pub rescue_y: f32,
    pub rescue_angle: f32,

    pub enemies: Vec<Enemy>,
    pub missiles: Vec<Missile>,
    pub bullets: Vec<EnemyBullet>,
    pub explosions: Vec<Explosion>,
    pub popups: Vec<ScorePopup>,

    pub frame_count: u64,
    pub state_timer: u16,
    pub attract_phase: u8,
    pub challenge_hits: u16,
    pub challenge_bonus_shown: u32,
    pub captured_banner_timer: u16,
    pub beam_owner: Option<usize>,
    pub beam_rows: usize,
    pub beam_x: f32,
    pub beam_y: f32,
    pub capture_target_x: f32,
    pub capture_target_y: f32,
    pub capture_ship_y: f32,

    // Name entry state
    pub name_initials: [char; 3],
    pub name_cursor: usize,
    pub name_repeat_cd: u16,

    // Internal input & timing
    prev_inputs: GameInputs,
    fire_cooldown: u16,
    attack_cooldown: u16,
    rng_state: u32,
    stars: Vec<Star>,
    star_scroll: f32,

    pub audio: GalagaAudio,
    pub audio_samples: Vec<f32>,
    pub framebuffer: Vec<u8>,
}

impl GalagaGame {
    pub fn new(free_play: bool) -> Self {
        let mut game = Self {
            mode: GameMode::Attract,
            free_play,
            credits: 0,
            two_player_game: false,
            active_player: 0,
            players: [PlayerProgress::new(3), PlayerProgress::new(3)],
            high_score: 20_000,
            leaderboard: vec![
                HighScoreEntry { initials: ['N', 'A', 'M'], score: 20_000 },
                HighScoreEntry { initials: ['G', 'A', 'L'], score: 15_000 },
                HighScoreEntry { initials: ['Z', 'A', 'K'], score: 12_000 },
                HighScoreEntry { initials: ['G', 'O', 'E'], score: 10_000 },
                HighScoreEntry { initials: ['B', 'O', 'S'], score: 8_000 },
            ],
            player_x: 112.0,
            player_visible: false,
            rescue_fighter_active: false,
            rescue_x: 0.0,
            rescue_y: 0.0,
            rescue_angle: 0.0,
            enemies: Vec::with_capacity(48),
            missiles: Vec::with_capacity(8),
            bullets: Vec::with_capacity(24),
            explosions: Vec::with_capacity(16),
            popups: Vec::with_capacity(8),
            frame_count: 0,
            state_timer: 0,
            attract_phase: 0,
            challenge_hits: 0,
            challenge_bonus_shown: 0,
            captured_banner_timer: 0,
            beam_owner: None,
            beam_rows: 0,
            beam_x: 0.0,
            beam_y: 0.0,
            capture_target_x: 0.0,
            capture_target_y: 0.0,
            capture_ship_y: PLAYER_Y,
            name_initials: ['A', 'A', 'A'],
            name_cursor: 0,
            name_repeat_cd: 0,
            prev_inputs: GameInputs::default(),
            fire_cooldown: 0,
            attack_cooldown: 90,
            rng_state: 0x1981_0923,
            stars: generate_starfield(),
            star_scroll: 0.0,
            audio: GalagaAudio::new(),
            audio_samples: Vec::with_capacity(735),
            framebuffer: vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
        };
        game.render();
        game
    }

    pub fn reset(&mut self) {
        self.mode = GameMode::Attract;
        self.attract_phase = 0;
        self.state_timer = 0;
        self.enemies.clear();
        self.missiles.clear();
        self.bullets.clear();
        self.explosions.clear();
        self.popups.clear();
        self.player_visible = false;
        self.rescue_fighter_active = false;
        self.beam_owner = None;
        self.audio = GalagaAudio::new();
    }

    #[inline]
    fn rand_u32(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x
    }

    #[inline]
    pub fn cur_player(&self) -> &PlayerProgress {
        &self.players[self.active_player]
    }

    #[inline]
    pub fn cur_player_mut(&mut self) -> &mut PlayerProgress {
        &mut self.players[self.active_player]
    }

    #[inline]
    pub fn is_challenging_stage(stage: u16) -> bool {
        stage >= 3 && (stage - 3) % 4 == 0
    }

    pub fn add_score(&mut self, pts: u32) {
        let p = &mut self.players[self.active_player];
        p.score += pts;
        if p.score >= p.next_extra_life {
            p.lives = p.lives.saturating_add(1);
            p.next_extra_life = if p.next_extra_life == 20_000 {
                70_000
            } else {
                p.next_extra_life + 70_000
            };
            self.audio.play_sfx(SfxKind::ExtraLife);
        }
        if p.score > self.high_score {
            self.high_score = p.score;
        }
    }

    /// Advances the entire game simulation, audio, and 224x288 framebuffer by one 60 Hz frame.
    pub fn step_frame(&mut self, inputs: GameInputs) {
        let coin_edge = (inputs.coin1 && !self.prev_inputs.coin1)
            || (inputs.coin2 && !self.prev_inputs.coin2);
        let start1_edge = inputs.start1 && !self.prev_inputs.start1;
        let start2_edge = inputs.start2 && !self.prev_inputs.start2;
        let fire_edge = inputs.fire && !self.prev_inputs.fire;

        if coin_edge && !self.free_play {
            self.credits = (self.credits + 1).min(99);
            self.audio.play_sfx(SfxKind::Coin);
            if self.mode == GameMode::Attract {
                self.attract_phase = 2; // Jump to PUSH START screen
                self.state_timer = 0;
            }
        }

        // Scroll starfield (faster during intros & capture)
        let star_speed = match self.mode {
            GameMode::StageIntro => 2.0,
            GameMode::CaptureSpin => 2.5,
            _ => 1.0,
        };
        self.star_scroll = (self.star_scroll + star_speed) % 256.0;

        match self.mode {
            GameMode::Attract => {
                self.state_timer += 1;
                if self.state_timer >= 360 {
                    self.state_timer = 0;
                    if self.credits > 0 || self.free_play {
                        self.attract_phase = 2;
                    } else {
                        self.attract_phase = (self.attract_phase + 1) % 3;
                    }
                }
                if start1_edge && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.start_new_game(false);
                } else if start2_edge && (self.free_play || self.credits >= 2) {
                    if !self.free_play {
                        self.credits -= 2;
                    }
                    self.start_new_game(true);
                }
            }
            GameMode::StageIntro => {
                self.state_timer += 1;
                if self.state_timer == 210 {
                    self.mode = GameMode::Playing;
                    self.state_timer = 0;
                    self.player_visible = true;
                }
            }
            GameMode::Playing => {
                self.update_playing(&inputs, fire_edge);
            }
            GameMode::PlayerDead => {
                self.update_effects();
                self.update_enemies_only();
                self.update_bullets_only();
                self.state_timer += 1;
                if self.state_timer >= 140 {
                    self.handle_post_death();
                }
            }
            GameMode::CaptureSpin => {
                self.update_effects();
                self.update_capture_spin();
            }
            GameMode::ChallengeResults => {
                self.update_effects();
                self.state_timer += 1;
                if self.state_timer == 30 && self.challenge_hits == 40 {
                    self.audio.play_music(MusicKind::ChallengePerfect);
                    self.add_score(10_000);
                } else if self.state_timer == 30 && self.challenge_hits > 0 {
                    self.audio.play_music(MusicKind::ChallengeIntro);
                    self.add_score(u32::from(self.challenge_hits) * 100);
                }
                if self.state_timer >= 260 {
                    self.advance_to_next_stage();
                }
            }
            GameMode::GameOverResults => {
                self.update_effects();
                self.state_timer += 1;
                if self.state_timer >= 240 || (fire_edge && self.state_timer > 45) {
                    self.finish_game_over();
                }
            }
            GameMode::NameEntry => {
                self.update_name_entry(&inputs, fire_edge);
            }
        }

        self.prev_inputs = inputs;
        self.frame_count += 1;
        self.audio.step_frame_audio(&mut self.audio_samples);
        self.render();
    }

    pub fn start_new_game(&mut self, two_players: bool) {
        self.two_player_game = two_players;
        self.active_player = 0;
        self.players = [PlayerProgress::new(3), PlayerProgress::new(3)];
        self.player_x = 112.0;
        self.player_visible = false;
        self.rescue_fighter_active = false;
        self.captured_banner_timer = 0;
        self.setup_stage(1, true);
    }

    fn setup_stage(&mut self, stage: u16, play_start_theme: bool) {
        self.players[self.active_player].stage = stage;
        self.enemies.clear();
        self.missiles.clear();
        self.bullets.clear();
        self.explosions.clear();
        self.popups.clear();
        self.beam_owner = None;
        self.beam_rows = 0;
        self.attack_cooldown = 120;
        self.mode = GameMode::StageIntro;
        self.state_timer = 0;
        self.challenge_hits = 0;
        self.challenge_bonus_shown = 0;

        if Self::is_challenging_stage(stage) {
            self.spawn_challenging_stage(stage);
            self.audio.play_music(MusicKind::ChallengeIntro);
        } else {
            self.spawn_normal_stage(stage);
            if play_start_theme {
                self.audio.play_music(MusicKind::StartTheme);
            }
        }
    }

    fn spawn_normal_stage(&mut self, stage: u16) {
        // 40 classic Galaga formation slots:
        // Row 0: Boss Galagas at cols 3..=6
        // Rows 1..=2: Butterflies at cols 1..=8
        // Rows 3..=4: Bees at cols 0..=9
        // Assigned across 5 entrance waves of 8 enemies!
        let mut wave_specs: Vec<(EnemyKind, usize, usize, usize, u8)> = Vec::with_capacity(40);

        // Wave 0: 4 Bees (inner) + 4 Butterflies (inner) from top center
        for &c in &[4, 5] {
            wave_specs.push((EnemyKind::Bee, c, 3, 0, 0));
            wave_specs.push((EnemyKind::Bee, c, 4, 0, 0));
            wave_specs.push((EnemyKind::Butterfly, c, 1, 0, 1));
            wave_specs.push((EnemyKind::Butterfly, c, 2, 0, 1));
        }
        // Wave 1: 4 Bosses + 4 Butterflies from bottom-left
        for c in 3..=6 {
            wave_specs.push((EnemyKind::Boss, c, 0, 1, 2));
            wave_specs.push((EnemyKind::Butterfly, c, 1 + (c % 2), 1, 2));
        }
        // Wave 2: 8 Butterflies from bottom-right
        for c in [1, 2, 7, 8] {
            wave_specs.push((EnemyKind::Butterfly, c, 1, 2, 3));
            wave_specs.push((EnemyKind::Butterfly, c, 2, 2, 3));
        }
        // Wave 3: 8 Bees from top-left
        for c in [2, 3, 6, 7] {
            wave_specs.push((EnemyKind::Bee, c, 3, 3, 4));
            wave_specs.push((EnemyKind::Bee, c, 4, 3, 4));
        }
        // Wave 4: 8 Bees from top-right
        for c in [0, 1, 8, 9] {
            wave_specs.push((EnemyKind::Bee, c, 3, 4, 5));
            wave_specs.push((EnemyKind::Bee, c, 4, 4, 5));
        }

        let mut wave_counts = [0usize; 5];
        for (idx, (kind, col, row, wave, path_kind)) in wave_specs.into_iter().enumerate() {
            let order = wave_counts[wave];
            wave_counts[wave] += 1;
            let delay = (wave as u16) * 85 + (order as u16) * 8;
            let (sx, sy) = entry_start_pos(path_kind, order);
            let hp = if kind == EnemyKind::Boss { 2 } else { 1 };
            self.enemies.push(Enemy {
                id: idx,
                kind,
                hp,
                state: EnemyState::WaitingEntry,
                wave_idx: wave,
                wave_order: order,
                entry_delay: delay,
                slot_col: col,
                slot_row: row,
                x: sx,
                y: sy,
                vx: 0.0,
                vy: 0.0,
                angle_deg: 0.0,
                t: 0.0,
                path_kind,
                state_timer: 0,
                boss_id: None,
                shots_left: if stage >= 2 { 1 } else { 0 },
                score_escort_count: 0,
                can_split: stage >= 4 && kind == EnemyKind::Bee && (idx % 7 == 0),
                split_child: false,
                alive: true,
            });
        }

        // Re-add Captured Fighter if this player had one captured earlier!
        if let Some((bcol, brow)) = self.players[self.active_player].captured_boss_slot {
            if let Some(boss) = self
                .enemies
                .iter()
                .find(|e| e.kind == EnemyKind::Boss && e.slot_col == bcol && e.slot_row == brow)
            {
                let boss_id = boss.id;
                let wave = boss.wave_idx;
                let order = boss.wave_order;
                let delay = boss.entry_delay;
                let (bx, by) = (boss.x, boss.y);
                let pk = boss.path_kind;
                self.enemies.push(Enemy {
                    id: 99,
                    kind: EnemyKind::CapturedFighter,
                    hp: 1,
                    state: EnemyState::WaitingEntry,
                    wave_idx: wave,
                    wave_order: order,
                    entry_delay: delay,
                    slot_col: bcol,
                    slot_row: 0,
                    x: bx,
                    y: by - 16.0,
                    vx: 0.0,
                    vy: 0.0,
                    angle_deg: 0.0,
                    t: 0.0,
                    path_kind: pk,
                    state_timer: 0,
                    boss_id: Some(boss_id),
                    shots_left: 0,
                    score_escort_count: 0,
                    can_split: false,
                    split_child: false,
                    alive: true,
                });
            }
        }
    }

    fn spawn_challenging_stage(&mut self, stage: u16) {
        let cycle = ((stage - 3) / 4) as usize;
        let enemy_kind = match cycle % 6 {
            0 => EnemyKind::Bee,
            1 => EnemyKind::Dragonfly,
            2 => EnemyKind::Mosquito,
            3 => EnemyKind::Enterprise,
            4 => EnemyKind::Galaxian,
            _ => EnemyKind::Scorpion,
        };
        for wave in 0..5usize {
            for order in 0..8usize {
                let id = wave * 8 + order;
                let pk = (wave as u8) % 5 + 10; // Challenging flight paths 10..14
                let (sx, sy) = entry_start_pos(pk, order);
                self.enemies.push(Enemy {
                    id,
                    kind: if wave == 2 && order < 2 {
                        EnemyKind::Boss
                    } else {
                        enemy_kind
                    },
                    hp: 1,
                    state: EnemyState::WaitingEntry,
                    wave_idx: wave,
                    wave_order: order,
                    entry_delay: (wave as u16) * 95 + (order as u16) * 7,
                    slot_col: order,
                    slot_row: wave,
                    x: sx,
                    y: sy,
                    vx: 0.0,
                    vy: 0.0,
                    angle_deg: 0.0,
                    t: 0.0,
                    path_kind: pk,
                    state_timer: 0,
                    boss_id: None,
                    shots_left: 0,
                    score_escort_count: 0,
                    can_split: false,
                    split_child: false,
                    alive: true,
                });
            }
        }
    }

    fn active_inputs_for_turn(&self, inputs: &GameInputs) -> (bool, bool, bool) {
        if self.two_player_game && self.active_player == 1 {
            // Allow either P1 or P2 controls on P2 turn so single-pad/keyboard users never get stuck
            (
                inputs.p2_left || inputs.left,
                inputs.p2_right || inputs.right,
                inputs.p2_fire || inputs.fire,
            )
        } else {
            (inputs.left, inputs.right, inputs.fire)
        }
    }

    fn update_playing(&mut self, inputs: &GameInputs, fire_edge: bool) {
        let (left, right, fire_held) = self.active_inputs_for_turn(inputs);
        let stage = self.players[self.active_player].stage;
        let challenging = Self::is_challenging_stage(stage);

        if self.captured_banner_timer > 0 {
            self.captured_banner_timer -= 1;
        }

        // Move fighter
        if self.player_visible {
            let dual = self.players[self.active_player].dual_fighter;
            let max_x = if dual { PLAYER_MAX_X - 16.0 } else { PLAYER_MAX_X };
            if left && !right {
                self.player_x = (self.player_x - PLAYER_SPEED).max(PLAYER_MIN_X);
            } else if right && !left {
                self.player_x = (self.player_x + PLAYER_SPEED).min(max_x);
            }

            // Fire missiles (up to 2 per fighter; 4 if dual fighter!)
            if self.fire_cooldown > 0 {
                self.fire_cooldown -= 1;
            }
            let fire_want = fire_edge || (fire_held && self.fire_cooldown == 0);
            let p2_fire_edge = inputs.p2_fire && !self.prev_inputs.p2_fire;
            if fire_want || (self.two_player_game && self.active_player == 1 && p2_fire_edge) {
                let max_missiles = if dual { 4 } else { 2 };
                let active_count = self.missiles.iter().filter(|m| m.active).count();
                if active_count < max_missiles && self.fire_cooldown == 0 {
                    self.missiles.push(Missile {
                        x: self.player_x,
                        y: PLAYER_Y - 10.0,
                        active: true,
                    });
                    if dual {
                        self.missiles.push(Missile {
                            x: self.player_x + 16.0,
                            y: PLAYER_Y - 10.0,
                            active: true,
                        });
                    }
                    self.players[self.active_player].shots_fired += if dual { 2 } else { 1 };
                    self.fire_cooldown = 9;
                    self.audio.play_sfx(SfxKind::Shoot);
                }
            }
        }

        // Update rescue fighter spiral docking
        if self.rescue_fighter_active {
            let target_x = self.player_x + 16.0;
            let dx = target_x - self.rescue_x;
            let dy = PLAYER_Y - self.rescue_y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 4.0 {
                self.rescue_fighter_active = false;
                self.players[self.active_player].dual_fighter = true;
                self.players[self.active_player].captured_boss_slot = None;
            } else {
                self.rescue_x += dx * 0.08;
                self.rescue_y += dy * 0.08;
                self.rescue_angle = (self.rescue_angle + 18.0) % 360.0;
            }
        }

        // Move missiles and check enemy collisions
        for m in &mut self.missiles {
            if m.active {
                m.y -= 6.5;
                if m.y < -12.0 {
                    m.active = false;
                }
            }
        }
        self.handle_missile_hits(challenging);
        self.missiles.retain(|m| m.active);

        // Enemy wave/attack updates
        self.update_enemies_only();
        if !challenging {
            self.schedule_attacks(stage);
        }
        self.update_bullets_only();
        self.check_player_hazards(challenging);
        self.update_effects();

        // Check stage completion
        let any_alive = self.enemies.iter().any(|e| e.alive);
        if !any_alive && self.explosions.is_empty() && !self.rescue_fighter_active {
            if challenging {
                self.mode = GameMode::ChallengeResults;
                self.state_timer = 0;
                self.challenge_bonus_shown = if self.challenge_hits == 40 {
                    10_000
                } else {
                    u32::from(self.challenge_hits) * 100
                };
            } else {
                self.advance_to_next_stage();
            }
        }
    }

    fn advance_to_next_stage(&mut self) {
        let next = self.players[self.active_player].stage.wrapping_add(1);
        let stage = if next == 0 { 1 } else { next };
        self.setup_stage(stage, false);
    }

    fn handle_missile_hits(&mut self, challenging: bool) {
        let mut new_popups = Vec::new();
        let mut new_explosions = Vec::new();
        let mut freed_boss_id: Option<usize> = None;
        let mut score_to_add = 0u32;
        let mut hits_delta = 0u32;

        for m in &mut self.missiles {
            if !m.active {
                continue;
            }
            for e in &mut self.enemies {
                if !e.alive || e.state == EnemyState::WaitingEntry {
                    continue;
                }
                if (m.x - e.x).abs() < 9.5 && (m.y - e.y).abs() < 9.5 {
                    m.active = false;
                    hits_delta += 1;
                    e.hp = e.hp.saturating_sub(1);
                    if e.hp > 0 {
                        self.audio.play_sfx(SfxKind::HitBossFirst);
                        break;
                    }

                    e.alive = false;
                    if self.beam_owner == Some(e.id) {
                        self.beam_owner = None;
                    }

                    if challenging {
                        self.challenge_hits += 1;
                        score_to_add += 100;
                        self.audio.play_sfx(SfxKind::ChallengeHit);
                        new_explosions.push(Explosion {
                            x: e.x,
                            y: e.y,
                            timer: 0,
                            is_player: false,
                        });
                        break;
                    }

                    // Normal stage scoring
                    let diving = e.state != EnemyState::InFormation;
                    let pts = match e.kind {
                        EnemyKind::Bee => if diving { 100 } else { 50 },
                        EnemyKind::Butterfly => if diving { 160 } else { 80 },
                        EnemyKind::Boss => {
                            freed_boss_id = Some(e.id);
                            if !diving {
                                150
                            } else {
                                match e.score_escort_count {
                                    0 => 400,
                                    1 => 800,
                                    _ => 1600,
                                }
                            }
                        }
                        EnemyKind::CapturedFighter => 1000,
                        EnemyKind::Scorpion | EnemyKind::Dragonfly | EnemyKind::Galaxian => {
                            if e.split_child { 160 } else { 500 }
                        }
                        _ => 200,
                    };
                    score_to_add += pts;

                    if pts >= 400 {
                        let spr = match pts {
                            400 => SPR_SCORE_400,
                            500 => SPR_SCORE_500,
                            800 => SPR_SCORE_800,
                            1000 => SPR_SCORE_1000,
                            1500 => SPR_SCORE_1500,
                            2000 => SPR_SCORE_2000,
                            _ => SPR_SCORE_150,
                        };
                        new_popups.push(ScorePopup {
                            x: e.x,
                            y: e.y,
                            sprite_idx: spr,
                            timer: 0,
                        });
                    }

                    match e.kind {
                        EnemyKind::Boss => self.audio.play_sfx(SfxKind::KillBoss),
                        EnemyKind::Butterfly => self.audio.play_sfx(SfxKind::HitButterfly),
                        _ => self.audio.play_sfx(SfxKind::HitBee),
                    }
                    new_explosions.push(Explosion {
                        x: e.x,
                        y: e.y,
                        timer: 0,
                        is_player: false,
                    });
                    break;
                }
            }
        }

        self.players[self.active_player].hits_landed += hits_delta;
        if score_to_add > 0 {
            self.add_score(score_to_add);
        }
        self.popups.extend(new_popups);
        self.explosions.extend(new_explosions);

        // If a Boss carrying a Captured Fighter was destroyed, rescue the Captured Fighter!
        if let Some(bid) = freed_boss_id {
            if let Some(cap) = self
                .enemies
                .iter_mut()
                .find(|e| e.alive && e.kind == EnemyKind::CapturedFighter && e.boss_id == Some(bid))
            {
                if cap.state != EnemyState::InFormation {
                    cap.alive = false;
                    self.rescue_fighter_active = true;
                    self.rescue_x = cap.x;
                    self.rescue_y = cap.y;
                    self.rescue_angle = 0.0;
                    self.audio.play_music(MusicKind::FighterRescued);
                } else {
                    // Boss was shot while docked in formation; detach captured fighter to dive solo
                    cap.boss_id = None;
                }
            }
        }
    }

    fn schedule_attacks(&mut self, stage: u16) {
        let all_entered = self
            .enemies
            .iter()
            .filter(|e| e.alive)
            .all(|e| e.state != EnemyState::WaitingEntry && e.state != EnemyState::Entering);
        if !all_entered {
            return;
        }

        if self.attack_cooldown > 0 {
            self.attack_cooldown -= 1;
            return;
        }

        let max_divers = (2 + (stage as usize / 2)).min(6);
        let current_divers = self
            .enemies
            .iter()
            .filter(|e| {
                e.alive
                    && matches!(
                        e.state,
                        EnemyState::Diving
                            | EnemyState::BeamDescent
                            | EnemyState::BeamFiring
                            | EnemyState::BeamRetract
                            | EnemyState::Returning
                    )
            })
            .count();

        if current_divers >= max_divers {
            self.attack_cooldown = 20;
            return;
        }

        let candidates: Vec<usize> = self
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.alive
                    && e.state == EnemyState::InFormation
                    && e.kind != EnemyKind::CapturedFighter
            })
            .map(|(i, _)| i)
            .collect();

        if candidates.is_empty() {
            return;
        }

        let pick_idx = candidates[(self.rand_u32() as usize) % candidates.len()];
        let picked_kind = self.enemies[pick_idx].kind;
        let picked_id = self.enemies[pick_idx].id;
        let picked_col = self.enemies[pick_idx].slot_col;
        let has_dual = self.players[self.active_player].dual_fighter;
        let has_captured = self.enemies.iter().any(|e| e.alive && e.kind == EnemyKind::CapturedFighter);

        // Decide if Boss uses tractor beam or escorted dive
        if picked_kind == EnemyKind::Boss && !has_dual && !has_captured && self.beam_owner.is_none() && (self.rand_u32() % 3 == 0) {
            self.enemies[pick_idx].state = EnemyState::BeamDescent;
            self.enemies[pick_idx].state_timer = 0;
            self.enemies[pick_idx].t = 0.0;
            self.beam_owner = Some(picked_id);
            self.audio.play_sfx(SfxKind::DiveSwoop);
        } else {
            self.enemies[pick_idx].state = EnemyState::Diving;
            self.enemies[pick_idx].state_timer = 0;
            self.enemies[pick_idx].t = 0.0;
            self.enemies[pick_idx].shots_left = 1 + (stage.min(4) / 2) as u8;

            // Boss escort butterflies or captured fighter!
            if picked_kind == EnemyKind::Boss {
                let mut escorts = 0u8;
                for e in &mut self.enemies {
                    if e.alive && e.kind == EnemyKind::CapturedFighter && e.boss_id == Some(picked_id) {
                        e.state = EnemyState::Diving;
                        e.state_timer = 0;
                        e.t = 0.0;
                    } else if e.alive
                        && e.kind == EnemyKind::Butterfly
                        && e.state == EnemyState::InFormation
                        && e.slot_row == 1
                        && (e.slot_col as isize - picked_col as isize).abs() <= 1
                        && escorts < 2
                    {
                        e.state = EnemyState::Diving;
                        e.state_timer = 0;
                        e.t = 0.0;
                        e.shots_left = 1;
                        escorts += 1;
                    }
                }
                self.enemies[pick_idx].score_escort_count = escorts;
            }
            self.audio.play_sfx(SfxKind::DiveSwoop);
        }

        self.attack_cooldown = (75u16).saturating_sub(stage * 4).max(26);
    }

    fn update_enemies_only(&mut self) {
        let breath = (self.frame_count as f32 * 0.035).sin();
        let stage = self.players[self.active_player].stage;
        let challenging = Self::is_challenging_stage(stage);
        let remaining = self.enemies.iter().filter(|e| e.alive).count();
        let panic_mode = !challenging && remaining <= 5;
        let player_x = self.player_x;

        let mut split_spawns = Vec::new();
        let mut bullet_spawns = Vec::new();
        let mut beam_sound_tick = false;
        let mut capture_trigger: Option<(usize, f32, f32)> = None;

        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive {
                continue;
            }
            let e = &mut self.enemies[i];
            match e.state {
                EnemyState::WaitingEntry => {
                    if e.entry_delay > 0 {
                        e.entry_delay -= 1;
                    } else {
                        e.state = EnemyState::Entering;
                        e.t = 0.0;
                    }
                }
                EnemyState::Entering => {
                    e.t += if challenging { 0.0115 } else { 0.014 };
                    let (target_x, target_y) = formation_pos(e.slot_col, e.slot_row, breath);
                    let (nx, ny, ang) = eval_entry_path(
                        e.path_kind,
                        e.t,
                        target_x,
                        target_y,
                        e.wave_order,
                    );
                    e.x = nx;
                    e.y = ny;
                    e.angle_deg = ang;

                    if !challenging && e.shots_left > 0 && (e.t - 0.55).abs() < 0.02 && stage >= 2 {
                        e.shots_left -= 1;
                        let dx = player_x - e.x;
                        let dy = (PLAYER_Y - e.y).max(20.0);
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        let spd = 2.6 + (stage.min(6) as f32) * 0.15;
                        bullet_spawns.push((e.x, e.y + 6.0, dx / len * spd, dy / len * spd));
                    }

                    if e.t >= 1.0 {
                        if challenging {
                            e.alive = false;
                        } else {
                            e.state = EnemyState::InFormation;
                            e.x = target_x;
                            e.y = target_y;
                            e.angle_deg = 0.0;
                        }
                    }
                }
                EnemyState::InFormation => {
                    let (tx, ty) = formation_pos(e.slot_col, e.slot_row, breath);
                    if e.kind == EnemyKind::CapturedFighter {
                        e.x = tx;
                        e.y = ty - 16.0;
                    } else {
                        e.x = tx;
                        e.y = ty;
                    }
                    e.angle_deg = 0.0;
                }
                EnemyState::Diving => {
                    e.state_timer += 1;
                    let spd = 2.1 + (stage.min(8) as f32) * 0.12;
                    let phase = e.state_timer as f32 * 0.08;
                    let sway = match e.kind {
                        EnemyKind::Butterfly => (phase * 1.4).sin() * 2.2,
                        EnemyKind::Bee => (phase * 0.9).sin() * 1.5,
                        _ => (phase * 0.7).sin() * 1.1,
                    };
                    let drift_x = ((player_x - e.x) * 0.015).clamp(-1.4, 1.4);
                    let vx = drift_x + sway;
                    let vy = spd;
                    e.x = (e.x + vx).clamp(12.0, SCREEN_WIDTH as f32 - 12.0);
                    e.y += vy;
                    e.angle_deg = vx.atan2(-vy).to_degrees().rem_euclid(360.0);

                    if e.can_split && e.y > 105.0 && e.y < 145.0 {
                        e.can_split = false;
                        split_spawns.push((e.x, e.y, e.slot_col, e.slot_row));
                    }

                    if e.shots_left > 0 && e.y > 90.0 && e.y < 195.0 && e.state_timer % 26 == 12 {
                        e.shots_left -= 1;
                        let dx = player_x - e.x;
                        let dy = (PLAYER_Y - e.y).max(20.0);
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        let bspd = 2.7 + (stage.min(8) as f32) * 0.14;
                        bullet_spawns.push((e.x, e.y + 6.0, dx / len * bspd, dy / len * bspd));
                    }

                    if e.y > SCREEN_HEIGHT as f32 + 16.0 {
                        e.y = -18.0;
                        if panic_mode {
                            e.x = (player_x + sway * 15.0).clamp(24.0, SCREEN_WIDTH as f32 - 24.0);
                        } else {
                            e.state = EnemyState::Returning;
                            e.state_timer = 0;
                        }
                    }
                }
                EnemyState::BeamDescent => {
                    let target_x = 112.0 + ((e.slot_col as f32 - 4.5) * 18.0);
                    let target_y = 176.0;
                    let dx = target_x - e.x;
                    let dy = target_y - e.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist < 3.0 {
                        e.x = target_x;
                        e.y = target_y;
                        e.angle_deg = 0.0;
                        e.state = EnemyState::BeamFiring;
                        e.state_timer = 0;
                        self.beam_x = e.x;
                        self.beam_y = e.y + 8.0;
                        self.beam_rows = 1;
                    } else {
                        let vx = dx / dist * 2.2;
                        let vy = dy / dist * 2.2;
                        e.x += vx;
                        e.y += vy;
                        e.angle_deg = vx.atan2(-vy).to_degrees().rem_euclid(360.0);
                    }
                }
                EnemyState::BeamFiring => {
                    e.state_timer += 1;
                    e.angle_deg = 0.0;
                    self.beam_x = e.x;
                    self.beam_y = e.y + 8.0;
                    self.beam_rows = (e.state_timer as usize / 6 + 1).min(10);
                    if e.state_timer % 8 == 1 {
                        beam_sound_tick = true;
                    }
                    if self.beam_rows >= 7
                        && self.player_visible
                        && !self.players[self.active_player].dual_fighter
                        && (player_x - e.x).abs() < 18.0
                    {
                        capture_trigger = Some((e.id, e.x, e.y));
                    }
                    if e.state_timer >= 180 {
                        e.state = EnemyState::BeamRetract;
                        e.state_timer = 0;
                    }
                }
                EnemyState::BeamRetract => {
                    e.state_timer += 1;
                    let left_rows = 10isize - (e.state_timer as isize / 4);
                    if left_rows <= 0 {
                        self.beam_rows = 0;
                        self.beam_owner = None;
                        e.state = EnemyState::Returning;
                        e.state_timer = 0;
                    } else {
                        self.beam_rows = left_rows as usize;
                    }
                }
                EnemyState::Returning => {
                    let (tx, ty) = formation_pos(e.slot_col, e.slot_row, breath);
                    let target_y = if e.kind == EnemyKind::CapturedFighter {
                        ty - 16.0
                    } else {
                        ty
                    };
                    let dx = tx - e.x;
                    let dy = target_y - e.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist < 3.0 {
                        e.x = tx;
                        e.y = target_y;
                        e.angle_deg = 0.0;
                        e.state = EnemyState::InFormation;
                    } else {
                        let vx = dx / dist * 2.2;
                        let vy = dy / dist * 2.2;
                        e.x += vx;
                        e.y += vy;
                        e.angle_deg = vx.atan2(-vy).to_degrees().rem_euclid(360.0);
                    }
                }
            }
        }

        if beam_sound_tick {
            self.audio.play_sfx(SfxKind::TractorBeamTick);
        }

        for (bx, by, bvx, bvy) in bullet_spawns {
            self.bullets.push(EnemyBullet {
                x: bx,
                y: by,
                vx: bvx,
                vy: bvy,
                active: true,
            });
        }

        for (sx, sy, col, row) in split_spawns {
            let base_id = self.enemies.len();
            for k in 0..2usize {
                self.enemies.push(Enemy {
                    id: base_id + k,
                    kind: EnemyKind::Scorpion,
                    hp: 1,
                    state: EnemyState::Diving,
                    wave_idx: 0,
                    wave_order: k,
                    entry_delay: 0,
                    slot_col: col,
                    slot_row: row,
                    x: sx + if k == 0 { -14.0 } else { 14.0 },
                    y: sy,
                    vx: 0.0,
                    vy: 0.0,
                    angle_deg: 180.0,
                    t: 0.0,
                    path_kind: 0,
                    state_timer: (k as u16) * 18,
                    boss_id: None,
                    shots_left: 1,
                    score_escort_count: 0,
                    can_split: false,
                    split_child: true,
                    alive: true,
                });
            }
        }

        if let Some((boss_id, bx, by)) = capture_trigger {
            self.mode = GameMode::CaptureSpin;
            self.state_timer = 0;
            self.capture_target_x = bx;
            self.capture_target_y = by - 16.0;
            self.capture_ship_y = PLAYER_Y;
            self.beam_owner = Some(boss_id);
            self.audio.play_sfx(SfxKind::CapturePull);
        }
    }

    fn update_capture_spin(&mut self) {
        self.state_timer += 1;
        // Spiral player fighter into the Boss's top capture slot
        let dx = self.capture_target_x - self.player_x;
        self.player_x += dx * 0.10;
        self.capture_ship_y -= 1.25;
        if self.capture_ship_y <= self.capture_target_y {
            self.player_visible = false;
            self.beam_rows = 0;
            if let Some(bid) = self.beam_owner.take() {
                if let Some(boss) = self.enemies.iter_mut().find(|e| e.id == bid) {
                    let bcol = boss.slot_col;
                    let brow = boss.slot_row;
                    boss.state = EnemyState::Returning;
                    self.players[self.active_player].captured_boss_slot = Some((bcol, brow));
                    self.enemies.push(Enemy {
                        id: self.enemies.len() + 100,
                        kind: EnemyKind::CapturedFighter,
                        hp: 1,
                        state: EnemyState::Returning,
                        wave_idx: 0,
                        wave_order: 0,
                        entry_delay: 0,
                        slot_col: bcol,
                        slot_row: 0,
                        x: self.capture_target_x,
                        y: self.capture_target_y,
                        vx: 0.0,
                        vy: 0.0,
                        angle_deg: 0.0,
                        t: 0.0,
                        path_kind: 0,
                        state_timer: 0,
                        boss_id: Some(bid),
                        shots_left: 0,
                        score_escort_count: 0,
                        can_split: false,
                        split_child: false,
                        alive: true,
                    });
                }
            }
            self.captured_banner_timer = 150;
            self.audio.play_music(MusicKind::FighterCaptured);
            self.mode = GameMode::PlayerDead;
            self.state_timer = 60;
        }
    }

    fn update_bullets_only(&mut self) {
        for b in &mut self.bullets {
            if b.active {
                b.x += b.vx;
                b.y += b.vy;
                if b.x < -8.0 || b.x > SCREEN_WIDTH as f32 + 8.0 || b.y > SCREEN_HEIGHT as f32 + 8.0 {
                    b.active = false;
                }
            }
        }
        self.bullets.retain(|b| b.active);
    }

    fn check_player_hazards(&mut self, challenging: bool) {
        if !self.player_visible || challenging {
            return;
        }
        let dual = self.players[self.active_player].dual_fighter;
        let check_hit = |px: f32, hx: f32, hy: f32| -> bool {
            (px - hx).abs() < 8.5 && (PLAYER_Y - hy).abs() < 9.5
        };

        let mut hit_ship: Option<usize> = None; // 0 = left/main, 1 = right dual
        for b in &mut self.bullets {
            if !b.active {
                continue;
            }
            if check_hit(self.player_x, b.x, b.y) {
                b.active = false;
                hit_ship = Some(0);
                break;
            } else if dual && check_hit(self.player_x + 16.0, b.x, b.y) {
                b.active = false;
                hit_ship = Some(1);
                break;
            }
        }

        if hit_ship.is_none() {
            for e in &mut self.enemies {
                if !e.alive || e.state == EnemyState::WaitingEntry {
                    continue;
                }
                if check_hit(self.player_x, e.x, e.y) {
                    e.alive = false;
                    hit_ship = Some(0);
                    break;
                } else if dual && check_hit(self.player_x + 16.0, e.x, e.y) {
                    e.alive = false;
                    hit_ship = Some(1);
                    break;
                }
            }
        }

        if let Some(which) = hit_ship {
            let ex_x = if which == 1 { self.player_x + 16.0 } else { self.player_x };
            self.explosions.push(Explosion {
                x: ex_x,
                y: PLAYER_Y,
                timer: 0,
                is_player: true,
            });
            self.audio.play_sfx(SfxKind::PlayerExplosion);

            if dual {
                self.players[self.active_player].dual_fighter = false;
                if which == 0 {
                    self.player_x += 16.0;
                }
            } else {
                self.player_visible = false;
                self.mode = GameMode::PlayerDead;
                self.state_timer = 0;
            }
        }
    }

    fn handle_post_death(&mut self) {
        self.bullets.clear();
        self.missiles.clear();
        // Return any diving enemies back to formation cleanly
        for e in &mut self.enemies {
            if e.alive && e.state != EnemyState::InFormation && e.state != EnemyState::WaitingEntry {
                e.state = EnemyState::Returning;
            }
        }

        self.players[self.active_player].lives =
            self.players[self.active_player].lives.saturating_sub(1);

        if self.two_player_game {
            let other = 1 - self.active_player;
            if self.players[other].lives > 0 {
                self.active_player = other;
            } else if self.players[self.active_player].lives == 0 {
                self.mode = GameMode::GameOverResults;
                self.state_timer = 0;
                return;
            }
        } else if self.players[self.active_player].lives == 0 {
            self.mode = GameMode::GameOverResults;
            self.state_timer = 0;
            return;
        }

        self.player_x = 112.0;
        self.player_visible = true;
        self.mode = GameMode::Playing;
        self.state_timer = 0;
    }

    fn finish_game_over(&mut self) {
        let score = self.players[self.active_player].score;
        let qualifies = self.leaderboard.len() < 5
            || self.leaderboard.iter().any(|e| score > e.score);
        if qualifies && score > 0 {
            self.mode = GameMode::NameEntry;
            self.name_initials = ['A', 'A', 'A'];
            self.name_cursor = 0;
            self.state_timer = 0;
            self.audio.play_music(MusicKind::NameEntryLoop);
        } else {
            self.mode = GameMode::Attract;
            self.attract_phase = 0;
            self.state_timer = 0;
            self.audio.stop_music();
        }
    }

    fn update_name_entry(&mut self, inputs: &GameInputs, fire_edge: bool) {
        if self.name_repeat_cd > 0 {
            self.name_repeat_cd -= 1;
        }
        let (left, right, _) = self.active_inputs_for_turn(inputs);
        if self.name_repeat_cd == 0 {
            if left {
                let c = self.name_initials[self.name_cursor] as u8;
                self.name_initials[self.name_cursor] = if c <= b'A' { 'Z' } else { (c - 1) as char };
                self.name_repeat_cd = 10;
            } else if right {
                let c = self.name_initials[self.name_cursor] as u8;
                self.name_initials[self.name_cursor] = if c >= b'Z' { 'A' } else { (c + 1) as char };
                self.name_repeat_cd = 10;
            }
        }
        if fire_edge {
            self.name_cursor += 1;
            if self.name_cursor >= 3 {
                let score = self.players[self.active_player].score;
                self.leaderboard.push(HighScoreEntry {
                    initials: self.name_initials,
                    score,
                });
                self.leaderboard.sort_by(|a, b| b.score.cmp(&a.score));
                self.leaderboard.truncate(5);
                self.audio.stop_music();
                self.mode = GameMode::Attract;
                self.attract_phase = 1;
                self.state_timer = 0;
            }
        }
    }

    fn update_effects(&mut self) {
        for ex in &mut self.explosions {
            ex.timer += 1;
        }
        self.explosions.retain(|ex| {
            let max_t = if ex.is_player { 32 } else { 20 };
            ex.timer < max_t
        });
        for p in &mut self.popups {
            p.timer += 1;
        }
        self.popups.retain(|p| p.timer < 55);
    }

    // =========================================================================
    // 224x288 Software Renderer
    // =========================================================================

    pub fn render(&mut self) {
        for px in self.framebuffer.chunks_exact_mut(4) {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 255;
        }

        // 1. Twinkling parallax starfield
        let bank_a = ((self.frame_count / 12) % 4) as u8;
        let bank_b = (bank_a + 1) & 3;
        let scroll_i = self.star_scroll as i32;
        for star in &self.stars {
            if star.bank != bank_a && star.bank != bank_b {
                continue;
            }
            let sx = (star.x as usize) % SCREEN_WIDTH;
            let sy = ((star.y as i32 + scroll_i).rem_euclid(256)) as usize;
            for sy_off in [sy, sy + 256] {
                if sy_off < SCREEN_HEIGHT {
                    put_pixel(&mut self.framebuffer, sx, sy_off, star.color);
                }
            }
        }

        // 2. Tractor Beam (if active)
        if self.beam_rows > 0 && self.beam_owner.is_some() {
            self.draw_tractor_beam();
        }

        // 3. Top & Bottom Arcade HUD
        self.draw_hud();

        // 4. Mode-specific screens & gameplay entities
        match self.mode {
            GameMode::Attract => self.draw_attract(),
            GameMode::StageIntro => {
                self.draw_stage_intro();
                self.draw_entities();
            }
            GameMode::Playing | GameMode::PlayerDead | GameMode::CaptureSpin => {
                self.draw_entities();
                if self.captured_banner_timer > 0 {
                    self.draw_text(6, 17, "FIGHTER CAPTURED", TILE_PAL_RED);
                }
            }
            GameMode::ChallengeResults => self.draw_challenge_results(),
            GameMode::GameOverResults => self.draw_game_over_results(),
            GameMode::NameEntry => self.draw_name_entry(),
        }
    }

    fn draw_hud(&mut self) {
        let blink = (self.frame_count / 16) % 2 == 0;
        if !(self.mode != GameMode::Attract && self.active_player == 0 && blink) {
            self.draw_text(3, 0, "1UP", TILE_PAL_RED);
        }
        self.draw_text(9, 0, "HIGH SCORE", TILE_PAL_RED);
        if self.two_player_game && !(self.active_player == 1 && blink) {
            self.draw_text(22, 0, "2UP", TILE_PAL_RED);
        }

        let p1_str = format!("{:>7}", self.players[0].score.max(0));
        let p1_disp = if self.players[0].score == 0 {
            "     00".to_string()
        } else {
            p1_str
        };
        if self.mode != GameMode::Attract || self.players[0].score > 0 {
            self.draw_text(0, 1, &p1_disp, TILE_PAL_WHITE);
        }
        let hi_str = format!("{:>7}", self.high_score);
        self.draw_text(10, 1, &hi_str, TILE_PAL_WHITE);
        if self.two_player_game {
            let p2_disp = if self.players[1].score == 0 {
                "     00".to_string()
            } else {
                format!("{:>7}", self.players[1].score)
            };
            self.draw_text(20, 1, &p2_disp, TILE_PAL_WHITE);
        }

        if self.mode == GameMode::Attract {
            if self.free_play {
                self.draw_text(1, 35, "FREE PLAY", TILE_PAL_WHITE);
            } else {
                let cred = format!("CREDIT {:>2}", self.credits);
                self.draw_text(1, 35, &cred, TILE_PAL_WHITE);
            }
        } else {
            // Extra lives icons (bottom-left, max 5 drawn)
            let lives_shown = self.cur_player().lives.saturating_sub(1).min(5) as usize;
            for i in 0..lives_shown {
                let bx = i * 16;
                let by = 272;
                // Extra life mini ship uses BADGE_TILES 0x4A..0x4D (TL, TR, BL, BR)
                self.draw_tile_raw(&BADGE_TILES[0x4A - 0x36], bx, by, TILE_PAL_LIFE);
                self.draw_tile_raw(&BADGE_TILES[0x4B - 0x36], bx + 8, by, TILE_PAL_LIFE);
                self.draw_tile_raw(&BADGE_TILES[0x4C - 0x36], bx, by + 8, TILE_PAL_LIFE);
                self.draw_tile_raw(&BADGE_TILES[0x4D - 0x36], bx + 8, by + 8, TILE_PAL_LIFE);
            }
            // Stage flags (bottom-right)
            self.draw_stage_flags(self.cur_player().stage);
        }
    }

    fn draw_stage_flags(&mut self, mut stage: u16) {
        let mut x = 224isize;
        let flags_2x2 = [(50, 0x46), (30, 0x42), (20, 0x3E), (10, 0x3A)];
        for (val, base) in flags_2x2 {
            while stage >= val && x >= 112 {
                stage -= val;
                x -= 16;
                let idx = base - 0x36;
                // Large 16x16 pennants are stored as TL (+0), BL (+1), TR (+2), BR (+3)
                self.draw_tile_raw(&BADGE_TILES[idx], x as usize, 272, TILE_PAL_FLAG_LARGE);
                self.draw_tile_raw(&BADGE_TILES[idx + 2], x as usize + 8, 272, TILE_PAL_FLAG_LARGE);
                self.draw_tile_raw(&BADGE_TILES[idx + 1], x as usize, 280, TILE_PAL_FLAG_LARGE);
                self.draw_tile_raw(&BADGE_TILES[idx + 3], x as usize + 8, 280, TILE_PAL_FLAG_LARGE);
            }
        }
        for (val, base) in [(5, 0x38), (1, 0x36)] {
            while stage >= val && x >= 112 {
                stage -= val;
                x -= 8;
                let idx = base - 0x36;
                self.draw_tile_raw(&BADGE_TILES[idx], x as usize, 272, TILE_PAL_FLAG_SMALL);
                self.draw_tile_raw(&BADGE_TILES[idx + 1], x as usize, 280, TILE_PAL_FLAG_SMALL);
            }
        }
    }

    fn draw_attract(&mut self) {
        match self.attract_phase {
            0 => {
                self.draw_text(11, 5, "GALAGA", TILE_PAL_CYAN);
                self.draw_text(7, 8, "- SCORE -", TILE_PAL_CYAN);

                self.draw_sprite_upright(SPR_BEE_BASE + 6, 62.0, 100.0, PAL_BEE, false, false);
                self.draw_text(11, 12, "50     100", TILE_PAL_CYAN);

                self.draw_sprite_upright(SPR_BUTTERFLY_BASE + 6, 62.0, 124.0, PAL_BUTTERFLY, false, false);
                self.draw_text(11, 15, "80     160", TILE_PAL_CYAN);

                self.draw_sprite_upright(SPR_BOSS_BASE + 6, 62.0, 148.0, PAL_BOSS_GREEN, false, false);
                self.draw_text(11, 18, "150    400", TILE_PAL_CYAN);

                self.draw_text(5, 22, "CAPTURED FIGHTER", TILE_PAL_YELLOW);
                self.draw_sprite_upright(SPR_FIGHTER_BASE + 6, 62.0, 200.0, PAL_CAPTURED_FIGHTER, false, false);
                self.draw_text(11, 25, "1000 PTS", TILE_PAL_WHITE);
            }
            1 => {
                self.draw_text(8, 6, "TOP 5 PLAYERS", TILE_PAL_CYAN);
                for i in 0..self.leaderboard.len().min(5) {
                    let y = 10 + i * 3;
                    let init: String = self.leaderboard[i].initials.iter().collect();
                    let row = format!("{}  {:>7}   {}", i + 1, self.leaderboard[i].score, init);
                    let pal = if i == 0 { TILE_PAL_YELLOW } else { TILE_PAL_WHITE };
                    self.draw_text(5, y, &row, pal);
                }
                self.draw_text(5, 28, "INSERT COIN OR", TILE_PAL_CYAN);
                self.draw_text(5, 30, "PRESS START!", TILE_PAL_CYAN);
            }
            _ => {
                self.draw_text(6, 12, "PUSH START BUTTON", TILE_PAL_CYAN);
                self.draw_sprite_upright(SPR_FIGHTER_BASE + 6, 20.0, 140.0, PAL_FIGHTER, false, false);
                self.draw_text(5, 17, "1ST BONUS FOR 20000 PTS", TILE_PAL_YELLOW);
                self.draw_sprite_upright(SPR_FIGHTER_BASE + 6, 20.0, 164.0, PAL_FIGHTER, false, false);
                self.draw_text(5, 20, "2ND BONUS FOR 70000 PTS", TILE_PAL_YELLOW);
                self.draw_sprite_upright(SPR_FIGHTER_BASE + 6, 20.0, 188.0, PAL_FIGHTER, false, false);
                self.draw_text(5, 23, "AND FOR EVERY 70000 PTS", TILE_PAL_YELLOW);
            }
        }
    }

    fn draw_stage_intro(&mut self) {
        let p_num = self.active_player + 1;
        let stage = self.cur_player().stage;
        let p_str = format!("PLAYER {}", p_num);
        self.draw_text(10, 16, &p_str, TILE_PAL_CYAN);
        if Self::is_challenging_stage(stage) {
            self.draw_text(6, 19, "CHALLENGING STAGE", TILE_PAL_CYAN);
        } else if self.state_timer > 60 {
            let st_str = format!("STAGE {}", stage);
            self.draw_text(10, 19, &st_str, TILE_PAL_CYAN);
            if self.state_timer > 130 {
                self.draw_text(10, 22, "READY !", TILE_PAL_RED);
            }
        }
    }

    fn draw_challenge_results(&mut self) {
        let hits = format!("NUMBER OF HITS {:>2}", self.challenge_hits);
        self.draw_text(5, 14, &hits, TILE_PAL_CYAN);
        if self.state_timer >= 30 {
            if self.challenge_hits == 40 {
                self.draw_text(10, 18, "PERFECT!", TILE_PAL_YELLOW);
                self.draw_text(4, 21, "SPECIAL BONUS 10000", TILE_PAL_RED);
            } else {
                let bon = format!("BONUS   {:>5}", self.challenge_bonus_shown);
                self.draw_text(7, 18, &bon, TILE_PAL_YELLOW);
            }
        }
    }

    fn draw_game_over_results(&mut self) {
        self.draw_text(9, 10, "GAME OVER", TILE_PAL_RED);
        self.draw_text(9, 14, "- RESULTS -", TILE_PAL_YELLOW);
        let p = self.cur_player();
        let shots = format!("SHOTS FIRED    {:>5}", p.shots_fired);
        let hits = format!("NUMBER OF HITS {:>5}", p.hits_landed);
        let pct = if p.shots_fired > 0 {
            (p.hits_landed as f32 / p.shots_fired as f32) * 100.0
        } else {
            0.0
        };
        let ratio = format!("HIT-MISS RATIO {:>4.1}%", pct);
        self.draw_text(4, 17, &shots, TILE_PAL_YELLOW);
        self.draw_text(4, 19, &hits, TILE_PAL_CYAN);
        self.draw_text(4, 21, &ratio, TILE_PAL_WHITE);
    }

    fn draw_name_entry(&mut self) {
        self.draw_text(7, 8, "CONGRATULATIONS!", TILE_PAL_YELLOW);
        self.draw_text(5, 11, "ENTER YOUR INITIALS", TILE_PAL_CYAN);
        let blink = (self.frame_count / 10) % 2 == 0;
        for i in 0..3 {
            let ch = self.name_initials[i];
            let pal = if i == self.name_cursor {
                if blink { TILE_PAL_YELLOW } else { TILE_PAL_RED }
            } else {
                TILE_PAL_WHITE
            };
            let s = ch.to_string();
            self.draw_text(12 + i * 2, 16, &s, pal);
        }
        self.draw_text(5, 22, "LEFT/RIGHT TO SELECT", TILE_PAL_WHITE);
        self.draw_text(7, 24, "FIRE TO CONFIRM", TILE_PAL_WHITE);
    }

    fn draw_tractor_beam(&mut self) {
        const BEAM_LAYOUT: [[u8; 6]; 10] = [
            [0x24, 0x4E, 0x50, 0x4F, 0x51, 0x24],
            [0x24, 0x52, 0x53, 0x54, 0x55, 0x24],
            [0x24, 0x56, 0x57, 0x58, 0x59, 0x24],
            [0x24, 0x5A, 0x5B, 0x5C, 0x5D, 0x24],
            [0x24, 0x5E, 0x5F, 0x60, 0x61, 0x24],
            [0x62, 0x63, 0x64, 0x65, 0x66, 0x67],
            [0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D],
            [0x6E, 0x6F, 0x70, 0x71, 0x72, 0x73],
            [0x74, 0x75, 0x76, 0x77, 0x78, 0x79],
            [0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x7F],
        ];
        let pal_idx = ((self.frame_count / 4) % 3) as usize;
        let pal = TILE_PAL_BEAM[pal_idx];
        let start_x = (self.beam_x as isize) - 24;
        let start_y = self.beam_y as isize;
        for row in 0..self.beam_rows.min(10) {
            for col in 0..6 {
                let code = BEAM_LAYOUT[row][col];
                if code == 0x24 {
                    continue;
                }
                let px = start_x + (col as isize) * 8;
                let py = start_y + (row as isize) * 8;
                if px >= 0 && px + 8 <= SCREEN_WIDTH as isize && py >= 0 && py + 8 <= SCREEN_HEIGHT as isize {
                    let tile = if code < 0x50 {
                        &BADGE_TILES[(code - 0x36) as usize]
                    } else {
                        &BEAM_TILES[(code - 0x50) as usize]
                    };
                    self.draw_tile_raw(tile, px as usize, py as usize, pal);
                }
            }
        }
    }

    fn draw_entities(&mut self) {
        // Player missiles
        for m in &self.missiles {
            if m.active {
                draw_sprite_fb(&mut self.framebuffer, SPR_PLAYER_MISSILE, m.x, m.y, PAL_MISSILE, false, false);
            }
        }

        // Enemies
        for e in &self.enemies {
            if !e.alive || e.state == EnemyState::WaitingEntry {
                continue;
            }
            let base = match e.kind {
                EnemyKind::Bee => SPR_BEE_BASE,
                EnemyKind::Butterfly => SPR_BUTTERFLY_BASE,
                EnemyKind::Boss => SPR_BOSS_BASE,
                EnemyKind::CapturedFighter => SPR_FIGHTER_BASE,
                EnemyKind::Scorpion => SPR_SCORPION_BASE,
                EnemyKind::Dragonfly => SPR_DRAGONFLY_BASE,
                EnemyKind::Galaxian => SPR_GALAXIAN_BASE,
                EnemyKind::Enterprise => SPR_ENTERPRISE_BASE,
                EnemyKind::Mosquito => SPR_MOSQUITO_BASE,
                EnemyKind::Ufo => SPR_UFO_BASE,
                EnemyKind::Shuttle => SPR_SHUTTLE,
            };
            let pal = match e.kind {
                EnemyKind::Bee => PAL_BEE,
                EnemyKind::Butterfly => PAL_BUTTERFLY,
                EnemyKind::Boss => {
                    if e.hp > 1 { PAL_BOSS_GREEN } else { PAL_BOSS_BLUE }
                }
                EnemyKind::CapturedFighter => PAL_CAPTURED_FIGHTER,
                EnemyKind::Scorpion => 4,
                EnemyKind::Dragonfly => 5,
                EnemyKind::Galaxian => 6,
                EnemyKind::Enterprise => 2,
                EnemyKind::Mosquito => 2,
                EnemyKind::Ufo => 2,
                EnemyKind::Shuttle => 7,
            };

            if e.kind == EnemyKind::Shuttle {
                draw_sprite_fb(&mut self.framebuffer, SPR_SHUTTLE, e.x, e.y, pal, false, false);
            } else {
                let (rot_off, fx, fy) = angle_to_sprite_frame(e.angle_deg);
                draw_sprite_fb(&mut self.framebuffer, base + rot_off, e.x, e.y, pal, fx, fy);
            }
        }

        // Enemy bullets
        for b in &self.bullets {
            if b.active {
                draw_sprite_fb(&mut self.framebuffer, SPR_ENEMY_BULLET, b.x, b.y, PAL_BULLET, false, false);
            }
        }

        // Player fighter(s)
        if self.mode == GameMode::CaptureSpin {
            let frame_off = ((self.frame_count / 2) % 7) as usize;
            draw_sprite_fb(
                &mut self.framebuffer,
                SPR_FIGHTER_BASE + frame_off,
                self.player_x,
                self.capture_ship_y,
                PAL_FIGHTER,
                false,
                false,
            );
        } else if self.player_visible {
            draw_sprite_fb(&mut self.framebuffer, SPR_FIGHTER_BASE + 6, self.player_x, PLAYER_Y, PAL_FIGHTER, false, false);
            if self.players[self.active_player].dual_fighter {
                draw_sprite_fb(
                    &mut self.framebuffer,
                    SPR_FIGHTER_BASE + 6,
                    self.player_x + 16.0,
                    PLAYER_Y,
                    PAL_FIGHTER,
                    false,
                    false,
                );
            }
        }

        if self.rescue_fighter_active {
            let (rot_off, fx, fy) = angle_to_sprite_frame(self.rescue_angle);
            draw_sprite_fb(
                &mut self.framebuffer,
                SPR_FIGHTER_BASE + rot_off,
                self.rescue_x,
                self.rescue_y,
                PAL_FIGHTER,
                fx,
                fy,
            );
        }

        // Explosions
        for ex in &self.explosions {
            if ex.is_player {
                let frame = ((ex.timer / 8) as usize).min(3);
                let base = SPR_PLAYER_EXP_BASE + frame * 4;
                draw_sprite_fb(&mut self.framebuffer, base, ex.x - 8.0, ex.y - 8.0, PAL_EXPLOSION, false, false);
                draw_sprite_fb(&mut self.framebuffer, base + 1, ex.x - 8.0, ex.y + 8.0, PAL_EXPLOSION, false, false);
                draw_sprite_fb(&mut self.framebuffer, base + 2, ex.x + 8.0, ex.y - 8.0, PAL_EXPLOSION, false, false);
                draw_sprite_fb(&mut self.framebuffer, base + 3, ex.x + 8.0, ex.y + 8.0, PAL_EXPLOSION, false, false);
            } else {
                let frame = ((ex.timer / 4) as usize).min(4);
                draw_sprite_fb(&mut self.framebuffer, SPR_ENEMY_EXP_FRAMES[frame], ex.x, ex.y, PAL_ENEMY_EXP, false, false);
            }
        }

        // Score popups
        for p in &self.popups {
            draw_sprite_fb(&mut self.framebuffer, p.sprite_idx, p.x, p.y, PAL_SCORE, false, false);
        }
    }

    fn draw_text(&mut self, tile_x: usize, tile_y: usize, text: &str, pal: [u8; 4]) {
        for (i, ch) in text.chars().enumerate() {
            let gx = (tile_x + i) * 8;
            let gy = tile_y * 8;
            if gx + 8 <= SCREEN_WIDTH && gy + 8 <= SCREEN_HEIGHT {
                let code = char_to_tile(ch);
                self.draw_tile_raw(&FONT_TILES[code], gx, gy, pal);
            }
        }
    }

    fn draw_tile_raw(&mut self, tile: &[u8; 64], x: usize, y: usize, pal: [u8; 4]) {
        for ty in 0..8 {
            for tx in 0..8 {
                let pix = tile[ty * 8 + tx] as usize;
                let col_idx = pal[pix];
                if col_idx == 15 {
                    continue;
                }
                put_pixel(&mut self.framebuffer, x + tx, y + ty, MASTER_PALETTE[col_idx as usize]);
            }
        }
    }

    fn draw_sprite_upright(
        &mut self,
        sprite_idx: usize,
        cx: f32,
        cy: f32,
        pal_idx: usize,
        flip_x: bool,
        flip_y: bool,
    ) {
        draw_sprite_fb(&mut self.framebuffer, sprite_idx, cx, cy, pal_idx, flip_x, flip_y);
    }
}

fn draw_sprite_fb(
    framebuffer: &mut [u8],
    sprite_idx: usize,
    cx: f32,
    cy: f32,
    pal_idx: usize,
    flip_x: bool,
    flip_y: bool,
) {
    let spr = &SPRITES[sprite_idx % 128];
    let pal = SPRITE_PALETTES[pal_idx % 15];
    let x0 = cx.round() as isize - 8;
    let y0 = cy.round() as isize - 8;
    for sy in 0..16isize {
        let py = y0 + sy;
        if !(0..SCREEN_HEIGHT as isize).contains(&py) {
            continue;
        }
        let src_y = if flip_y { 15 - sy } else { sy } as usize;
        for sx in 0..16isize {
            let px = x0 + sx;
            if !(0..SCREEN_WIDTH as isize).contains(&px) {
                continue;
            }
            let src_x = if flip_x { 15 - sx } else { sx } as usize;
            let pix = spr[src_y * 16 + src_x] as usize;
            let col_idx = pal[pix];
            if col_idx == 15 {
                continue;
            }
            put_pixel(
                framebuffer,
                px as usize,
                py as usize,
                MASTER_PALETTE[col_idx as usize],
            );
        }
    }
}

#[inline]
fn put_pixel(framebuffer: &mut [u8], x: usize, y: usize, rgb: [u8; 3]) {
    let idx = (y * SCREEN_WIDTH + x) * 4;
    framebuffer[idx] = rgb[0];
    framebuffer[idx + 1] = rgb[1];
    framebuffer[idx + 2] = rgb[2];
    framebuffer[idx + 3] = 255;
}

/// Maps heading `angle_deg` (`0 = up, 90 = right, 180 = down, 270 = left`)
/// to `(sprite_offset 0..=6, flip_x, flip_y)` using our decoded 7-frame quadrant sprites.
/// Note: frame `0` faces left (270 deg), frame `6` faces up (0 deg).
fn angle_to_sprite_frame(angle_deg: f32) -> (usize, bool, bool) {
    let a = angle_deg.rem_euclid(360.0);
    // Quantize to 24 steps of 15 degrees
    let step = ((a + 7.5) / 15.0).floor() as usize % 24;
    match step {
        0 => (6, false, false),
        1..=5 => (6 - step, true, false),
        6 => (0, true, false),
        7..=11 => (step - 6, true, true),
        12 => (6, false, true),
        13..=17 => (18 - step, false, true),
        18 => (0, false, false),
        _ => (step - 18, false, false),
    }
}

fn formation_pos(col: usize, row: usize, breath: f32) -> (f32, f32) {
    let dx = (col as f32) - 4.5;
    let spacing_x = 16.0 + breath * 1.4;
    let spacing_y = 14.0 + breath * 0.4;
    let x = 112.0 + dx * spacing_x;
    let y = 46.0 + (row as f32) * spacing_y;
    (x, y)
}

fn entry_start_pos(path_kind: u8, order: usize) -> (f32, f32) {
    match path_kind {
        0 | 1 => (108.0 + (order % 2) as f32 * 8.0, -14.0),
        2 | 11 => (-16.0, 210.0),
        3 | 12 => (240.0, 210.0),
        4 | 13 => (-16.0, 32.0),
        _ => (240.0, 32.0),
    }
}

fn eval_entry_path(
    path_kind: u8,
    t: f32,
    tx: f32,
    ty: f32,
    order: usize,
) -> (f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let side = if order % 2 == 0 { -1.0 } else { 1.0 };

    // Smooth curved waypoints using cubic interpolation
    let (p0, p1, p2, p3) = match path_kind {
        // Wave 1: twin loops from top center
        0 | 1 => (
            (112.0 + side * 6.0, -14.0),
            (112.0 + side * 72.0, 90.0),
            (112.0 + side * 88.0, 190.0),
            (tx, ty),
        ),
        // Wave 2: swoop up from bottom-left
        2 => (
            (-16.0, 215.0),
            (95.0, 185.0),
            (48.0, 115.0),
            (tx, ty),
        ),
        // Wave 3: swoop up from bottom-right
        3 => (
            (240.0, 215.0),
            (129.0, 185.0),
            (176.0, 115.0),
            (tx, ty),
        ),
        // Wave 4: figure-8 from top-left
        4 => (
            (-16.0, 24.0),
            (150.0, 95.0),
            (55.0, 175.0),
            (tx, ty),
        ),
        // Wave 5: figure-8 from top-right
        5 => (
            (240.0, 24.0),
            (74.0, 95.0),
            (169.0, 175.0),
            (tx, ty),
        ),
        // Challenging stage tracks 10..14 (exit cleanly offscreen at t=1)
        10 => (
            (112.0 + side * 8.0, -16.0),
            (112.0 + side * 95.0, 110.0),
            (112.0 - side * 85.0, 195.0),
            (112.0 + side * 120.0, -24.0),
        ),
        11 => (
            (-18.0, 210.0),
            (130.0, 145.0),
            (195.0, 80.0),
            (-24.0, 24.0),
        ),
        12 => (
            (242.0, 210.0),
            (94.0, 145.0),
            (29.0, 80.0),
            (248.0, 24.0),
        ),
        13 => (
            (-18.0, 40.0),
            (195.0, 105.0),
            (35.0, 180.0),
            (248.0, 160.0),
        ),
        _ => (
            (242.0, 40.0),
            (29.0, 105.0),
            (189.0, 180.0),
            (-24.0, 160.0),
        ),
    };

    let (x, y) = cubic_bezier(p0, p1, p2, p3, t);
    let (dx, dy) = cubic_bezier_deriv(p0, p1, p2, p3, t);
    let ang = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
    (x, y, ang)
}

#[inline]
fn cubic_bezier(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let tt = t * t;
    let uu = u * u;
    let uuu = uu * u;
    let ttt = tt * t;
    (
        uuu * p0.0 + 3.0 * uu * t * p1.0 + 3.0 * u * tt * p2.0 + ttt * p3.0,
        uuu * p0.1 + 3.0 * uu * t * p1.1 + 3.0 * u * tt * p2.1 + ttt * p3.1,
    )
}

#[inline]
fn cubic_bezier_deriv(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        3.0 * u * u * (p1.0 - p0.0) + 6.0 * u * t * (p2.0 - p1.0) + 3.0 * t * t * (p3.0 - p2.0),
        3.0 * u * u * (p1.1 - p0.1) + 6.0 * u * t * (p2.1 - p1.1) + 3.0 * t * t * (p3.1 - p2.1),
    )
}

fn generate_starfield() -> Vec<Star> {
    let levels = [0x00u8, 0x66, 0x99, 0xFF];
    let mut stars = Vec::with_capacity(256);
    let mut lfsr = 0u16;
    for y in 0..256u16 {
        for x in 0..256u16 {
            let b = ((lfsr >> 15) ^ (lfsr >> 13) ^ (lfsr >> 12) ^ (lfsr >> 10) ^ 1) & 1;
            lfsr = (lfsr << 1) | b;
            if (lfsr & 0xFF) == 0x7A {
                let cbits = (lfsr >> 8) as u8;
                let r = levels[(cbits & 3) as usize];
                let g = levels[((cbits >> 2) & 3) as usize];
                let bl = levels[((cbits >> 4) & 3) as usize];
                if r == 0 && g == 0 && bl == 0 {
                    continue;
                }
                let bank = ((cbits >> 6) & 3) as u8;
                stars.push(Star {
                    x,
                    y,
                    color: [r, g, bl],
                    bank,
                });
            }
        }
    }
    stars
}
