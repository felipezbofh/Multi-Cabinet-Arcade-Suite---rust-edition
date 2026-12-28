#![allow(dead_code)]
//! Standalone native Teenage Mutant Ninja Turtles 2.5D belt-scrolling arcade engine.
//! Renders into a 320x224 widescreen RGBA framebuffer (offloaded via `gpu::GpuOffload`).

use super::assets::{
    ascii_color_idx, foot_clan_colors, glyph_5x7, turtle_bandana_colors, AsciiSprite,
    MASTER_PALETTE, SPR_BARREL, SPR_BOOMERANG, SPR_FIREBALL, SPR_HUD_PORTRAIT, SPR_HYDRANT,
    SPR_LASER_BOLT, SPR_MOUSER_0, SPR_MOUSER_1, SPR_PIZZA_BOX, SPR_SHURIKEN,
};
use super::assets_bg::{
    decode_screen_rgba, decode_screen_scrolled_rgba, BG_HIGH_SCORES, BG_INTRO_ROOFTOP,
    BG_INTRO_SPLINTER, BG_PROFILE_LEO, BG_SKYLINE, BG_STAGE1_FIRE, BG_STAGE2_STREET,
    BG_TITLE_CLEAN, BG_TURTLE_POWER,
};
use super::assets_spr::{
    blit_k_sprite, blit_k_sprite_tinted, SPR_K_DON_ATK, SPR_K_DON_IDLE, SPR_K_FOOT_ATK,
    SPR_K_FOOT_HURT, SPR_K_FOOT_WALK0, SPR_K_FOOT_WALK1, SPR_K_LEO_ATK, SPR_K_LEO_IDLE,
    SPR_K_LEO_JKICK, SPR_K_LEO_JUMP, SPR_K_LEO_SPIN, SPR_K_LEO_WALK0, SPR_K_LEO_WALK1,
    SPR_K_MIKE_IDLE, SPR_K_RAPH_ATK, SPR_K_RAPH_IDLE, SPR_K_ROCKSTEADY_ATK,
    SPR_K_ROCKSTEADY_WALK0, SPR_K_ROCKSTEADY_WALK1, SPR_K_RODNEY,
};
use super::audio::{MusicTrack, TmntAudio, SAMPLES_PER_FRAME};
use super::gpu::{ARCADE_HEIGHT, ARCADE_WIDTH};

pub const WIDTH: usize = ARCADE_WIDTH;   // 320
pub const HEIGHT: usize = ARCADE_HEIGHT; // 224

pub const Z_MIN: f32 = 124.0;
pub const Z_MAX: f32 = 206.0;
pub const STAGE_LENGTH: f32 = 960.0;
pub const PLAYER_MAX_HP: i32 = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInputs {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub attack: bool,
    pub jump: bool,
    pub special: bool,
    pub p2_up: bool,
    pub p2_down: bool,
    pub p2_left: bool,
    pub p2_right: bool,
    pub p2_attack: bool,
    pub p2_jump: bool,
    pub p2_special: bool,
    pub coin1: bool,
    pub coin2: bool,
    pub start1: bool,
    pub start2: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Attract,
    CharacterSelect,
    StageIntro,
    Playing,
    StageClear,
    HighScoreEntry,
    Victory,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurtleId {
    Leonardo = 0,
    Michelangelo = 1,
    Donatello = 2,
    Raphael = 3,
}

impl TurtleId {
    pub const ALL: [TurtleId; 4] = [
        TurtleId::Leonardo,
        TurtleId::Michelangelo,
        TurtleId::Donatello,
        TurtleId::Raphael,
    ];

    pub fn from_index(idx: usize) -> Self {
        Self::ALL[idx % 4]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Leonardo => "LEONARDO",
            Self::Michelangelo => "MICHELANGELO",
            Self::Donatello => "DONATELLO",
            Self::Raphael => "RAPHAEL",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Leonardo => "LEO",
            Self::Michelangelo => "MIKE",
            Self::Donatello => "DON",
            Self::Raphael => "RAPH",
        }
    }

    pub fn weapon_name(self) -> &'static str {
        match self {
            Self::Leonardo => "KATANAS",
            Self::Michelangelo => "NUNCHUCKS",
            Self::Donatello => "BO STAFF",
            Self::Raphael => "TWIN SAI",
        }
    }

    /// `(walk_speed, attack_reach_px, attack_damage)`
    pub fn stats(self) -> (f32, f32, i32) {
        match self {
            Self::Leonardo => (1.75, 30.0, 4),
            Self::Michelangelo => (1.85, 27.0, 4),
            Self::Donatello => (1.65, 36.0, 5),
            Self::Raphael => (1.98, 25.0, 4),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TurtlePlayer {
    pub active: bool,
    pub turtle: TurtleId,
    pub locked_select: bool,
    pub score: u32,
    pub lives: i32,
    pub hp: i32,
    pub x: f32,
    pub z: f32,
    pub y_air: f32,
    pub vy: f32,
    pub facing_right: bool,
    pub walk_anim: u16,
    pub attack_timer: u8,
    pub attack_hit_applied: bool,
    pub special_timer: u8,
    pub combo_step: u8,
    pub combo_window: u8,
    pub hurt_timer: u8,
    pub invuln_timer: u8,
    pub respawn_timer: u8,
    pub next_extra_life: u32,
}

impl TurtlePlayer {
    pub fn new(turtle: TurtleId, active: bool, spawn_x: f32, spawn_z: f32) -> Self {
        Self {
            active,
            turtle,
            locked_select: false,
            score: 0,
            lives: 3,
            hp: PLAYER_MAX_HP,
            x: spawn_x,
            z: spawn_z,
            y_air: 0.0,
            vy: 0.0,
            facing_right: true,
            walk_anim: 0,
            attack_timer: 0,
            attack_hit_applied: false,
            special_timer: 0,
            combo_step: 0,
            combo_window: 0,
            hurt_timer: 0,
            invuln_timer: 0,
            respawn_timer: 0,
            next_extra_life: 1_500,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    FootPurple,
    FootBlueShuriken,
    FootYellowBoomerang,
    FootCrimsonElite,
    Mouser,
    BossRocksteady,
    BossBebop,
    BossBaxter,
    BossShredder,
}

impl EnemyKind {
    pub fn is_boss(self) -> bool {
        matches!(
            self,
            Self::BossRocksteady | Self::BossBebop | Self::BossBaxter | Self::BossShredder
        )
    }

    pub fn max_hp(self) -> i32 {
        match self {
            Self::Mouser => 5,
            Self::FootPurple => 8,
            Self::FootBlueShuriken => 8,
            Self::FootYellowBoomerang => 10,
            Self::FootCrimsonElite => 12,
            Self::BossRocksteady => 42,
            Self::BossBebop => 48,
            Self::BossBaxter => 52,
            Self::BossShredder => 64,
        }
    }

    pub fn points(self) -> u32 {
        match self {
            Self::Mouser => 30,
            Self::FootPurple => 40,
            Self::FootBlueShuriken => 50,
            Self::FootYellowBoomerang => 60,
            Self::FootCrimsonElite => 80,
            Self::BossRocksteady => 400,
            Self::BossBebop => 500,
            Self::BossBaxter => 600,
            Self::BossShredder => 1_000,
        }
    }

    pub fn boss_title(self) -> &'static str {
        match self {
            Self::BossRocksteady => "ROCKSTEADY",
            Self::BossBebop => "BEBOP",
            Self::BossBaxter => "BAXTER",
            Self::BossShredder => "SHREDDER",
            _ => "",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub x: f32,
    pub z: f32,
    pub y_air: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub facing_right: bool,
    pub anim: u16,
    pub ai_timer: u16,
    pub attack_timer: u8,
    pub hurt_timer: u8,
    pub charge_vx: f32,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    Shuriken,
    Boomerang,
    LaserBolt,
    Fireball,
    RollingProp,
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub kind: ProjectileKind,
    pub from_player: bool,
    pub x: f32,
    pub z: f32,
    pub vx: f32,
    pub damage: i32,
    pub life: u16,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    PizzaBox,
    Barrel,
    Hydrant,
}

#[derive(Clone, Debug)]
pub struct StageProp {
    pub kind: PropKind,
    pub x: f32,
    pub z: f32,
    pub hp: i32,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct HitSpark {
    pub x: f32,
    pub y: f32,
    pub text: &'static str,
    pub color: [u8; 3],
    pub timer: u8,
}

#[derive(Clone, Debug)]
pub struct HighScoreEntry {
    pub initials: [char; 3],
    pub turtle: TurtleId,
    pub score: u32,
    pub stage: u32,
}

pub struct TmntGame {
    pub state: GameState,
    pub free_play: bool,
    pub credits: u8,
    pub two_player: bool,
    pub stage: u32, // 1..=4
    pub camera_x: f32,
    pub wave_index: usize,
    pub wave_locked: bool,
    pub boss_spawned: bool,
    pub go_arrow_timer: u16,

    pub players: [TurtlePlayer; 2],
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub props: Vec<StageProp>,
    pub sparks: Vec<HitSpark>,

    pub high_score: u32,
    pub high_scores: Vec<HighScoreEntry>,
    pub hs_player_idx: usize,
    pub hs_initials: [char; 3],
    pub hs_cursor: usize,
    pub hs_cooldown: u8,

    pub select_timer: u16,
    pub state_timer: u16,
    pub frame_count: u64,
    rng_state: u64,
    prev_inputs: GameInputs,

    pub audio: TmntAudio,
    pub last_audio_samples: [f32; SAMPLES_PER_FRAME],
    pub framebuffer: Vec<u8>,
}

impl TmntGame {
    pub fn new(free_play: bool) -> Self {
        let high_scores = vec![
            HighScoreEntry { initials: ['L', 'E', 'O'], turtle: TurtleId::Leonardo, score: 2_850, stage: 4 },
            HighScoreEntry { initials: ['M', 'I', 'K'], turtle: TurtleId::Michelangelo, score: 2_240, stage: 3 },
            HighScoreEntry { initials: ['D', 'O', 'N'], turtle: TurtleId::Donatello, score: 1_780, stage: 3 },
            HighScoreEntry { initials: ['R', 'A', 'F'], turtle: TurtleId::Raphael, score: 1_320, stage: 2 },
            HighScoreEntry { initials: ['A', 'P', 'R'], turtle: TurtleId::Leonardo, score: 890, stage: 1 },
        ];
        let mut game = Self {
            state: GameState::Attract,
            free_play,
            credits: 0,
            two_player: false,
            stage: 1,
            camera_x: 0.0,
            wave_index: 0,
            wave_locked: false,
            boss_spawned: false,
            go_arrow_timer: 0,
            players: [
                TurtlePlayer::new(TurtleId::Leonardo, true, 54.0, 162.0),
                TurtlePlayer::new(TurtleId::Michelangelo, false, 82.0, 184.0),
            ],
            enemies: Vec::new(),
            projectiles: Vec::new(),
            props: Vec::new(),
            sparks: Vec::new(),
            high_score: 2_850,
            high_scores,
            hs_player_idx: 0,
            hs_initials: ['L', 'E', 'O'],
            hs_cursor: 0,
            hs_cooldown: 0,
            select_timer: 0,
            state_timer: 0,
            frame_count: 0,
            rng_state: 0x7417_CAFE_BEEF_1234,
            prev_inputs: GameInputs::default(),
            audio: TmntAudio::new(),
            last_audio_samples: [0.0; SAMPLES_PER_FRAME],
            framebuffer: vec![0u8; WIDTH * HEIGHT * 4],
        };
        game.render();
        game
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

    pub fn add_score(&mut self, player_idx: usize, pts: u32) {
        let mut extra = false;
        {
            let p = &mut self.players[player_idx];
            p.score = p.score.saturating_add(pts);
            while p.score >= p.next_extra_life {
                p.lives += 1;
                p.next_extra_life = p.next_extra_life.saturating_add(2_000);
                extra = true;
            }
            if p.score > self.high_score {
                self.high_score = p.score;
            }
        }
        if extra {
            self.audio.play_cowabunga();
        }
    }

    fn enter_character_select(&mut self, two_player: bool) {
        self.two_player = two_player;
        self.stage = 1;
        self.players = [
            TurtlePlayer::new(TurtleId::Leonardo, true, 56.0, 160.0),
            TurtlePlayer::new(TurtleId::Michelangelo, two_player, 84.0, 184.0),
        ];
        self.select_timer = 420;
        self.state = GameState::CharacterSelect;
        self.audio.play_start();
        self.audio.set_music(MusicTrack::CharacterSelect);
    }

    pub fn init_stage(&mut self, stage_num: u32) {
        self.stage = stage_num.clamp(1, 4);
        self.camera_x = 0.0;
        self.wave_index = 0;
        self.wave_locked = false;
        self.boss_spawned = false;
        self.go_arrow_timer = 0;
        self.enemies.clear();
        self.projectiles.clear();
        self.props.clear();
        self.sparks.clear();

        // Position active Turtles at stage entrance
        for (i, p) in self.players.iter_mut().enumerate() {
            if p.active {
                p.x = 48.0 + (i as f32) * 26.0;
                p.z = 156.0 + (i as f32) * 22.0;
                p.y_air = 0.0;
                p.vy = 0.0;
                p.facing_right = true;
                p.hp = PLAYER_MAX_HP;
                p.attack_timer = 0;
                p.special_timer = 0;
                p.hurt_timer = 0;
                p.invuln_timer = 30;
            }
        }

        // Populate stage props & pizza pickups!
        let prop_kind = if self.stage == 2 {
            PropKind::Hydrant
        } else {
            PropKind::Barrel
        };
        self.props.push(StageProp { kind: prop_kind, x: 240.0, z: 152.0, hp: 1, active: true });
        self.props.push(StageProp { kind: PropKind::PizzaBox, x: 430.0, z: 174.0, hp: 1, active: true });
        self.props.push(StageProp { kind: prop_kind, x: 560.0, z: 146.0, hp: 1, active: true });
        self.props.push(StageProp { kind: PropKind::PizzaBox, x: 740.0, z: 168.0, hp: 1, active: true });

        // Spawn Wave 0 right away so action starts immediately!
        self.spawn_wave(0);
    }

    pub fn spawn_enemy(&mut self, kind: EnemyKind, x: f32, z: f32) {
        let hp = kind.max_hp();
        self.enemies.push(Enemy {
            kind,
            x,
            z: z.clamp(Z_MIN, Z_MAX),
            y_air: 0.0,
            hp,
            max_hp: hp,
            facing_right: false,
            anim: 0,
            ai_timer: 25,
            attack_timer: 0,
            hurt_timer: 0,
            charge_vx: 0.0,
            active: true,
        });
    }

    fn spawn_wave(&mut self, wave: usize) {
        self.wave_locked = true;
        let base_x = self.camera_x;
        match wave {
            0 => {
                self.spawn_enemy(EnemyKind::FootPurple, base_x + 280.0, 150.0);
                self.spawn_enemy(EnemyKind::FootPurple, base_x + 315.0, 182.0);
                if self.stage >= 2 {
                    self.spawn_enemy(EnemyKind::FootBlueShuriken, base_x + 335.0, 166.0);
                }
            }
            1 => {
                self.spawn_enemy(EnemyKind::FootBlueShuriken, base_x + 325.0, 145.0);
                self.spawn_enemy(EnemyKind::FootYellowBoomerang, base_x + 345.0, 188.0);
                self.spawn_enemy(EnemyKind::FootPurple, base_x - 18.0, 165.0);
                if self.stage == 3 {
                    self.spawn_enemy(EnemyKind::Mouser, base_x + 305.0, 172.0);
                    self.spawn_enemy(EnemyKind::Mouser, base_x + 320.0, 158.0);
                }
            }
            2 => {
                self.spawn_enemy(EnemyKind::FootCrimsonElite, base_x + 320.0, 152.0);
                self.spawn_enemy(EnemyKind::FootYellowBoomerang, base_x + 345.0, 186.0);
                self.spawn_enemy(EnemyKind::FootPurple, base_x - 20.0, 170.0);
            }
            _ => {
                self.boss_spawned = true;
                let boss = match self.stage {
                    1 => EnemyKind::BossRocksteady,
                    2 => EnemyKind::BossBebop,
                    3 => EnemyKind::BossBaxter,
                    _ => EnemyKind::BossShredder,
                };
                self.spawn_enemy(boss, base_x + 275.0, 166.0);
                self.spawn_enemy(EnemyKind::FootPurple, base_x + 320.0, 192.0);
                self.audio.set_music(MusicTrack::BossBattle);
            }
        }
    }

    pub fn step_frame(&mut self, inputs: GameInputs) {
        self.frame_count = self.frame_count.wrapping_add(1);

        let coin_edge = (inputs.coin1 && !self.prev_inputs.coin1)
            || (inputs.coin2 && !self.prev_inputs.coin2);
        let s1_edge = inputs.start1 && !self.prev_inputs.start1;
        let s2_edge = inputs.start2 && !self.prev_inputs.start2;

        if coin_edge {
            self.credits = self.credits.saturating_add(1).min(99);
            self.audio.play_coin();
        }

        for sp in &mut self.sparks {
            sp.timer = sp.timer.saturating_sub(1);
        }
        self.sparks.retain(|s| s.timer > 0);
        if self.go_arrow_timer > 0 {
            self.go_arrow_timer -= 1;
        }

        match self.state {
            GameState::Attract => {
                self.audio.set_music(MusicTrack::None);
                if s1_edge && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.enter_character_select(false);
                } else if s2_edge && (self.free_play || self.credits >= 2) {
                    if !self.free_play {
                        self.credits -= 2;
                    }
                    self.enter_character_select(true);
                }
            }
            GameState::CharacterSelect => {
                self.update_character_select(&inputs, s1_edge, s2_edge);
            }
            GameState::StageIntro => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Playing;
                    self.audio.set_music(match self.stage {
                        1 => MusicTrack::StageAction,
                        2 => MusicTrack::Stage2Action,
                        _ => MusicTrack::Stage3Action,
                    });
                    if self.stage == 1 {
                        self.audio.play_fire_voice();
                    } else {
                        self.audio.play_attack_voice();
                    }
                }
            }
            GameState::Playing => {
                // Allow P2 mid-game join!
                if !self.players[1].active && s2_edge && (self.free_play || self.credits >= 1) {
                    if !self.free_play {
                        self.credits -= 1;
                    }
                    self.two_player = true;
                    let p2_turtle = if self.players[0].turtle == TurtleId::Michelangelo {
                        TurtleId::Donatello
                    } else {
                        TurtleId::Michelangelo
                    };
                    self.players[1] =
                        TurtlePlayer::new(p2_turtle, true, self.camera_x + 64.0, 180.0);
                    self.audio.play_cowabunga();
                }
                self.update_playing(&inputs);
            }
            GameState::StageClear => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else if self.stage < 4 {
                    let next_stage = self.stage + 1;
                    self.init_stage(next_stage);
                    self.state = GameState::StageIntro;
                    self.state_timer = 75;
                } else {
                    for p in &mut self.players {
                        if p.active {
                            p.score = p.score.saturating_add(10_000);
                            if p.score > self.high_score {
                                self.high_score = p.score;
                            }
                        }
                    }
                    self.state = GameState::Victory;
                    self.state_timer = 480;
                    self.audio.play_cowabunga();
                    self.audio.set_music(MusicTrack::CharacterSelect);
                }
            }
            GameState::Victory => {
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                    // Allow skipping the celebration early into Next Loop after 2 seconds
                    if self.state_timer < 360 && (s1_edge || inputs.attack) {
                        self.state_timer = 0;
                    }
                } else {
                    // Automatically continue into the next arcade loop with +1 extra life & full HP!
                    for p in &mut self.players {
                        if p.active {
                            p.lives = (p.lives + 1).min(9);
                            p.hp = PLAYER_MAX_HP;
                        }
                    }
                    self.init_stage(1);
                    self.state = GameState::StageIntro;
                    self.state_timer = 75;
                    self.audio.play_cowabunga();
                }
            }
            GameState::HighScoreEntry => {
                self.update_high_score_entry(&inputs);
            }
            GameState::GameOver => {
                self.audio.set_music(MusicTrack::None);
                if self.state_timer > 0 {
                    self.state_timer -= 1;
                } else {
                    self.state = GameState::Attract;
                }
            }
        }

        self.prev_inputs = inputs;
        self.last_audio_samples = self.audio.step_frame();
        self.render();
    }

    fn update_character_select(&mut self, inp: &GameInputs, s1_edge: bool, s2_edge: bool) {
        if !self.two_player && s2_edge && (self.free_play || self.credits >= 1) {
            if !self.free_play {
                self.credits -= 1;
            }
            self.two_player = true;
            self.players[1].active = true;
        }

        // Player 1 selection
        if !self.players[0].locked_select {
            let l_edge = inp.left && !self.prev_inputs.left;
            let r_edge = inp.right && !self.prev_inputs.right;
            let confirm = (inp.attack && !self.prev_inputs.attack)
                || (inp.jump && !self.prev_inputs.jump)
                || s1_edge;
            if l_edge {
                self.players[0].turtle =
                    TurtleId::from_index((self.players[0].turtle as usize + 3) % 4);
                self.audio.play_weapon_whoosh();
            } else if r_edge {
                self.players[0].turtle =
                    TurtleId::from_index((self.players[0].turtle as usize + 1) % 4);
                self.audio.play_weapon_whoosh();
            } else if confirm {
                self.players[0].locked_select = true;
                self.audio.play_cowabunga();
            }
        }

        // Player 2 selection
        if self.two_player && !self.players[1].locked_select {
            let l_edge = inp.p2_left && !self.prev_inputs.p2_left;
            let r_edge = inp.p2_right && !self.prev_inputs.p2_right;
            let confirm = (inp.p2_attack && !self.prev_inputs.p2_attack)
                || (inp.p2_jump && !self.prev_inputs.p2_jump)
                || s2_edge;
            if l_edge {
                self.players[1].turtle =
                    TurtleId::from_index((self.players[1].turtle as usize + 3) % 4);
                self.audio.play_weapon_whoosh();
            } else if r_edge {
                self.players[1].turtle =
                    TurtleId::from_index((self.players[1].turtle as usize + 1) % 4);
                self.audio.play_weapon_whoosh();
            } else if confirm {
                self.players[1].locked_select = true;
                self.audio.play_cowabunga();
            }
        }

        if self.select_timer > 0 {
            self.select_timer -= 1;
        }
        let all_locked = self.players[0].locked_select
            && (!self.two_player || self.players[1].locked_select);
        if all_locked || self.select_timer == 0 {
            self.init_stage(1);
            self.state = GameState::StageIntro;
            self.state_timer = 75;
            self.audio.play_cowabunga();
        }
    }

    fn update_playing(&mut self, inputs: &GameInputs) {
        // 1. Update active Turtle players
        for pidx in 0..2 {
            if !self.players[pidx].active {
                continue;
            }
            self.update_single_player(pidx, inputs);
        }

        // 2. Scroll camera & trigger waves
        let mut lead_x = self.camera_x;
        for p in &self.players {
            if p.active {
                lead_x = lead_x.max(p.x - 120.0);
            }
        }
        let max_cam = (STAGE_LENGTH - WIDTH as f32).max(0.0);
        if !self.wave_locked {
            self.camera_x = lead_x.clamp(self.camera_x, max_cam);
            let triggers = [0.0, 210.0, 430.0, 640.0];
            let next_w = self.wave_index + 1;
            if next_w < triggers.len() && self.camera_x >= triggers[next_w] {
                self.wave_index = next_w;
                self.spawn_wave(next_w);
            }
        }

        // 3. Update stage props & pizza pickups
        self.update_props();

        // 4. Update enemies & boss AI
        self.update_enemies();

        // 5. Update projectiles
        self.update_projectiles();

        // 6. Check wave unlock or stage clear
        if self.wave_locked && self.enemies.iter().all(|e| !e.active) {
            self.wave_locked = false;
            if self.boss_spawned {
                self.add_score(0, 200);
                if self.players[1].active {
                    self.add_score(1, 200);
                }
                self.state = GameState::StageClear;
                self.state_timer = 110;
                self.audio.play_stage_clear();
                return;
            } else {
                self.go_arrow_timer = 110;
            }
        }

        // 7. Check all players defeated
        if !self.players[0].active && !self.players[1].active {
            self.begin_post_game_flow();
        }
    }

    fn update_single_player(&mut self, pidx: usize, inp: &GameInputs) {
        let (up, down, left, right, atk, jmp, spc, prev_atk, prev_jmp, prev_spc) = if pidx == 0 {
            (
                inp.up,
                inp.down,
                inp.left,
                inp.right,
                inp.attack,
                inp.jump,
                inp.special,
                self.prev_inputs.attack,
                self.prev_inputs.jump,
                self.prev_inputs.special,
            )
        } else {
            (
                inp.p2_up,
                inp.p2_down,
                inp.p2_left,
                inp.p2_right,
                inp.p2_attack,
                inp.p2_jump,
                inp.p2_special,
                self.prev_inputs.p2_attack,
                self.prev_inputs.p2_jump,
                self.prev_inputs.p2_special,
            )
        };

        let atk_edge = atk && !prev_atk;
        let jmp_edge = jmp && !prev_jmp;
        let spc_edge = (spc && !prev_spc) || (atk_edge && jmp_edge);

        let (spd, reach, base_dmg) = self.players[pidx].turtle.stats();

        {
            let p = &mut self.players[pidx];
            if p.invuln_timer > 0 {
                p.invuln_timer -= 1;
            }
            if p.combo_window > 0 {
                p.combo_window -= 1;
            } else {
                p.combo_step = 0;
            }
            if p.hurt_timer > 0 {
                p.hurt_timer -= 1;
                return;
            }
            if p.special_timer > 0 {
                p.special_timer -= 1;
            }
            if p.attack_timer > 0 {
                p.attack_timer -= 1;
            }

            // Trigger Special 360 Spinning Power Slash!
            if spc_edge && p.special_timer == 0 {
                p.special_timer = 18;
                p.attack_timer = 0;
                p.invuln_timer = p.invuln_timer.max(18);
                self.audio.play_special_slash();
            } else if jmp_edge && p.y_air <= 0.1 && p.attack_timer == 0 {
                p.vy = 4.6;
                p.y_air = 0.5;
                self.audio.play_jump();
            } else if atk_edge && p.attack_timer == 0 && p.special_timer == 0 {
                p.attack_timer = 13;
                p.attack_hit_applied = false;
                p.combo_step = (p.combo_step + 1) % 3;
                p.combo_window = 28;
                self.audio.play_weapon_whoosh();
            }

            // Jump arc gravity
            if p.y_air > 0.0 || p.vy > 0.0 {
                p.y_air += p.vy;
                p.vy -= 0.28;
                if p.y_air <= 0.0 {
                    p.y_air = 0.0;
                    p.vy = 0.0;
                }
            }

            // 8-way 2.5D belt movement (allowed freely in air or when not grounded-attacking)
            let can_walk = p.y_air > 0.0 || (p.attack_timer == 0 && p.special_timer == 0);
            if can_walk {
                let mut dx = 0.0f32;
                let mut dz = 0.0f32;
                if left {
                    dx -= 1.0;
                    p.facing_right = false;
                }
                if right {
                    dx += 1.0;
                    p.facing_right = true;
                }
                if up {
                    dz -= 0.72;
                }
                if down {
                    dz += 0.72;
                }
                if dx != 0.0 || dz != 0.0 {
                    p.x += dx * spd;
                    p.z = (p.z + dz * spd).clamp(Z_MIN, Z_MAX);
                    p.walk_anim = p.walk_anim.wrapping_add(1);
                }
            }

            let min_x = self.camera_x + 14.0;
            let max_x = self.camera_x + WIDTH as f32 - 14.0;
            p.x = p.x.clamp(min_x, max_x);
        }

        // Apply player melee / jump-kick / special hitboxes!
        let (px, pz, py_air, facing_r, atk_t, hit_done, spc_t, combo) = {
            let p = &self.players[pidx];
            (
                p.x,
                p.z,
                p.y_air,
                p.facing_right,
                p.attack_timer,
                p.attack_hit_applied,
                p.special_timer,
                p.combo_step,
            )
        };

        if spc_t == 12 || spc_t == 6 {
            self.apply_player_strike(pidx, px, pz, py_air, reach + 10.0, base_dmg + 3, true);
        } else if atk_t > 0 && !hit_done && atk_t <= 9 {
            self.players[pidx].attack_hit_applied = true;
            let dir_sign = if facing_r { 1.0 } else { -1.0 };
            let hx = px + dir_sign * (reach * 0.65);
            let dmg = base_dmg + if combo == 0 { 2 } else { 0 } + if py_air > 4.0 { 1 } else { 0 };
            self.apply_player_strike(pidx, hx, pz, py_air, reach * 0.75, dmg, false);
        }
    }

    fn apply_player_strike(
        &mut self,
        pidx: usize,
        hx: f32,
        hz: f32,
        hy_air: f32,
        radius_x: f32,
        dmg: i32,
        area_spin: bool,
    ) {
        let mut pts_earned = 0u32;
        let mut hit_any = false;
        let mut boss_ko = false;

        for e in &mut self.enemies {
            if !e.active {
                continue;
            }
            let dx = (e.x - hx).abs();
            let dz = (e.z - hz).abs();
            let dy = (e.y_air - hy_air).abs();
            if dx <= radius_x && dz <= 16.0 && dy <= 24.0 {
                e.hp -= dmg;
                e.hurt_timer = 10;
                let push = if e.x >= self.players[pidx].x { 5.0 } else { -5.0 };
                e.x += if area_spin { push * 1.4 } else { push };
                hit_any = true;
                self.sparks.push(HitSpark {
                    x: e.x,
                    y: e.z - e.y_air - 18.0,
                    text: if area_spin { "POW!" } else { "BAM!" },
                    color: [255, 238, 64],
                    timer: 14,
                });
                if e.hp <= 0 {
                    e.active = false;
                    pts_earned += e.kind.points();
                    if e.kind.is_boss() {
                        boss_ko = true;
                    }
                }
            }
        }

        // Smash barrels & fire hydrants into rolling projectiles!
        let facing_sign = if self.players[pidx].facing_right { 1.0 } else { -1.0 };
        for prop in &mut self.props {
            if !prop.active || prop.kind == PropKind::PizzaBox {
                continue;
            }
            if (prop.x - hx).abs() <= radius_x && (prop.z - hz).abs() <= 16.0 {
                prop.active = false;
                hit_any = true;
                self.projectiles.push(Projectile {
                    kind: ProjectileKind::RollingProp,
                    from_player: true,
                    x: prop.x,
                    z: prop.z,
                    vx: facing_sign * 4.2,
                    damage: 8,
                    life: 75,
                    active: true,
                });
            }
        }

        if boss_ko {
            self.audio.play_explosion();
        } else if hit_any {
            self.audio.play_hit_thwack();
        }
        if pts_earned > 0 {
            self.add_score(pidx, pts_earned);
        }
    }

    fn update_props(&mut self) {
        for pidx in 0..2 {
            if !self.players[pidx].active {
                continue;
            }
            let px = self.players[pidx].x;
            let pz = self.players[pidx].z;
            let mut ate_pizza = false;
            for prop in &mut self.props {
                if prop.active
                    && prop.kind == PropKind::PizzaBox
                    && (prop.x - px).abs() < 18.0
                    && (prop.z - pz).abs() < 14.0
                {
                    prop.active = false;
                    ate_pizza = true;
                }
            }
            if ate_pizza {
                self.players[pidx].hp = (self.players[pidx].hp + 12).min(PLAYER_MAX_HP);
                self.add_score(pidx, 50);
                self.audio.play_pizza_pickup();
                self.sparks.push(HitSpark {
                    x: px,
                    y: pz - 26.0,
                    text: "PIZZA!",
                    color: [120, 255, 96],
                    timer: 26,
                });
            }
        }
        self.props.retain(|p| p.active);
    }

    fn update_enemies(&mut self) {
        for idx in 0..self.enemies.len() {
            if !self.enemies[idx].active {
                continue;
            }
            if self.enemies[idx].hurt_timer > 0 {
                self.enemies[idx].hurt_timer -= 1;
                continue;
            }
            if self.enemies[idx].attack_timer > 0 {
                self.enemies[idx].attack_timer -= 1;
            }

            // Pick closest active Turtle target
            let ex = self.enemies[idx].x;
            let ez = self.enemies[idx].z;
            let mut target_idx = None;
            let mut best_d2 = f32::MAX;
            for (pi, p) in self.players.iter().enumerate() {
                if p.active {
                    let d2 = (p.x - ex).powi(2) + (p.z - ez).powi(2);
                    if d2 < best_d2 {
                        best_d2 = d2;
                        target_idx = Some(pi);
                    }
                }
            }
            let Some(ti) = target_idx else {
                continue;
            };
            let tx = self.players[ti].x;
            let tz = self.players[ti].z;

            let kind = self.enemies[idx].kind;
            self.enemies[idx].facing_right = tx >= ex;
            self.enemies[idx].anim = self.enemies[idx].anim.wrapping_add(1);

            // Boss charge momentum
            if self.enemies[idx].charge_vx.abs() > 0.1 {
                let cvx = self.enemies[idx].charge_vx;
                self.enemies[idx].x = (self.enemies[idx].x + cvx)
                    .clamp(self.camera_x + 18.0, self.camera_x + WIDTH as f32 - 18.0);
                self.enemies[idx].charge_vx *= 0.94;
                if (tx - self.enemies[idx].x).abs() < 20.0 && (tz - ez).abs() < 14.0 {
                    self.damage_player(ti, 4);
                }
                continue;
            }

            let dx = tx - ex;
            let dz = tz - ez;
            let move_spd = match kind {
                EnemyKind::Mouser => 1.35,
                EnemyKind::FootCrimsonElite | EnemyKind::BossShredder => 1.25,
                EnemyKind::BossBaxter => 1.10,
                _ => 0.95,
            };

            let ranged = matches!(
                kind,
                EnemyKind::FootBlueShuriken
                    | EnemyKind::FootYellowBoomerang
                    | EnemyKind::BossBaxter
            );
            let stop_dist = if ranged { 95.0 } else { 22.0 };

            if dx.abs() > stop_dist {
                self.enemies[idx].x += dx.signum() * move_spd;
            }
            if dz.abs() > 5.0 {
                self.enemies[idx].z = (ez + dz.signum() * move_spd * 0.65).clamp(Z_MIN, Z_MAX);
            }

            if self.enemies[idx].ai_timer > 0 {
                self.enemies[idx].ai_timer -= 1;
            } else {
                let r = self.next_rand();
                let dir_sign = if tx >= ex { 1.0 } else { -1.0 };
                match kind {
                    EnemyKind::FootBlueShuriken => {
                        self.enemies[idx].attack_timer = 14;
                        self.enemies[idx].ai_timer = 75;
                        self.projectiles.push(Projectile {
                            kind: ProjectileKind::Shuriken,
                            from_player: false,
                            x: ex + dir_sign * 10.0,
                            z: ez,
                            vx: dir_sign * 2.8,
                            damage: 2,
                            life: 110,
                            active: true,
                        });
                    }
                    EnemyKind::FootYellowBoomerang => {
                        self.enemies[idx].attack_timer = 14;
                        self.enemies[idx].ai_timer = 85;
                        self.projectiles.push(Projectile {
                            kind: ProjectileKind::Boomerang,
                            from_player: false,
                            x: ex + dir_sign * 10.0,
                            z: ez,
                            vx: dir_sign * 2.5,
                            damage: 3,
                            life: 110,
                            active: true,
                        });
                    }
                    EnemyKind::BossRocksteady | EnemyKind::BossBebop => {
                        self.enemies[idx].attack_timer = 18;
                        self.enemies[idx].ai_timer = 70;
                        if (r & 1) == 0 {
                            self.enemies[idx].charge_vx = dir_sign * 3.8;
                        } else {
                            self.projectiles.push(Projectile {
                                kind: ProjectileKind::LaserBolt,
                                from_player: false,
                                x: ex + dir_sign * 14.0,
                                z: ez,
                                vx: dir_sign * 3.3,
                                damage: 3,
                                life: 100,
                                active: true,
                            });
                        }
                    }
                    EnemyKind::BossBaxter => {
                        self.enemies[idx].attack_timer = 16;
                        self.enemies[idx].ai_timer = 62;
                        self.projectiles.push(Projectile {
                            kind: ProjectileKind::LaserBolt,
                            from_player: false,
                            x: ex + dir_sign * 12.0,
                            z: ez,
                            vx: dir_sign * 3.1,
                            damage: 3,
                            life: 100,
                            active: true,
                        });
                    }
                    EnemyKind::BossShredder => {
                        self.enemies[idx].attack_timer = 18;
                        self.enemies[idx].ai_timer = 54;
                        if dx.abs() < 34.0 && dz.abs() < 16.0 {
                            self.damage_player(ti, 4);
                        } else {
                            self.projectiles.push(Projectile {
                                kind: ProjectileKind::Fireball,
                                from_player: false,
                                x: ex + dir_sign * 14.0,
                                z: ez,
                                vx: dir_sign * 3.5,
                                damage: 4,
                                life: 100,
                                active: true,
                            });
                        }
                    }
                    _ => {
                        self.enemies[idx].ai_timer = 38;
                        if dx.abs() <= 25.0 && dz.abs() <= 13.0 {
                            self.enemies[idx].attack_timer = 14;
                            self.damage_player(ti, 2);
                        }
                    }
                }
            }
        }
        self.enemies.retain(|e| e.active);
    }

    fn update_projectiles(&mut self) {
        let mut hit_player: Option<(usize, i32)> = None;
        for proj in &mut self.projectiles {
            if !proj.active {
                continue;
            }
            proj.x += proj.vx;
            if proj.life > 0 {
                proj.life -= 1;
            } else {
                proj.active = false;
                continue;
            }

            if proj.from_player {
                for e in &mut self.enemies {
                    if e.active && (e.x - proj.x).abs() < 18.0 && (e.z - proj.z).abs() < 15.0 {
                        e.hp -= proj.damage;
                        e.hurt_timer = 10;
                        if e.hp <= 0 {
                            e.active = false;
                        }
                    }
                }
            } else {
                for (pi, p) in self.players.iter().enumerate() {
                    if p.active
                        && p.y_air < 12.0
                        && (p.x - proj.x).abs() < 13.0
                        && (p.z - proj.z).abs() < 11.0
                    {
                        proj.active = false;
                        hit_player = Some((pi, proj.damage));
                        break;
                    }
                }
            }
        }
        if let Some((pi, dmg)) = hit_player {
            self.damage_player(pi, dmg);
        }
        self.projectiles.retain(|p| p.active);
    }

    pub fn damage_player(&mut self, pidx: usize, dmg: i32) {
        let p = &mut self.players[pidx];
        if !p.active || p.invuln_timer > 0 {
            return;
        }
        p.hp -= dmg;
        p.hurt_timer = 12;
        p.invuln_timer = 36;
        self.audio.play_shell_shock();
        if p.hp <= 0 {
            p.lives -= 1;
            if p.lives > 0 {
                p.hp = PLAYER_MAX_HP;
                p.invuln_timer = 75;
            } else {
                p.hp = 0;
                p.active = false;
            }
        }
    }

    fn begin_post_game_flow(&mut self) {
        let best_idx = if self.players[1].score > self.players[0].score {
            1
        } else {
            0
        };
        let sc = self.players[best_idx].score;
        let qualifies = sc > 0
            && (self.high_scores.len() < 5
                || sc > self.high_scores.last().map(|h| h.score).unwrap_or(0));
        if qualifies {
            self.hs_player_idx = best_idx;
            self.hs_initials = ['A', 'A', 'A'];
            self.hs_cursor = 0;
            self.hs_cooldown = 10;
            self.state = GameState::HighScoreEntry;
        } else {
            self.state = GameState::GameOver;
            self.state_timer = 130;
        }
    }

    fn update_high_score_entry(&mut self, inp: &GameInputs) {
        if self.hs_cooldown > 0 {
            self.hs_cooldown -= 1;
            return;
        }
        let confirm = (inp.attack && !self.prev_inputs.attack)
            || (inp.jump && !self.prev_inputs.jump)
            || (inp.start1 && !self.prev_inputs.start1);
        if inp.up || inp.right {
            let ch = &mut self.hs_initials[self.hs_cursor];
            *ch = if *ch == 'Z' { 'A' } else { ((*ch as u8) + 1) as char };
            self.hs_cooldown = 7;
        } else if inp.down || inp.left {
            let ch = &mut self.hs_initials[self.hs_cursor];
            *ch = if *ch == 'A' { 'Z' } else { ((*ch as u8) - 1) as char };
            self.hs_cooldown = 7;
        } else if confirm {
            if self.hs_cursor < 2 {
                self.hs_cursor += 1;
                self.hs_cooldown = 10;
            } else {
                let p = &self.players[self.hs_player_idx];
                self.high_scores.push(HighScoreEntry {
                    initials: self.hs_initials,
                    turtle: p.turtle,
                    score: p.score,
                    stage: self.stage,
                });
                self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
                self.high_scores.truncate(5);
                if let Some(top) = self.high_scores.first() {
                    self.high_score = self.high_score.max(top.score);
                }
                self.state = GameState::GameOver;
                self.state_timer = 120;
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

    fn draw_oval_shadow(&mut self, cx: i32, cy: i32, rx: i32, ry: i32) {
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                if (dx * dx) * (ry * ry).max(1) + (dy * dy) * (rx * rx).max(1)
                    <= (rx * rx * ry * ry)
                {
                    if x_in(cx + dx) && y_in(cy + dy) {
                        let i = ((cy + dy) as usize * WIDTH + (cx + dx) as usize) * 4;
                        self.framebuffer[i] = self.framebuffer[i] / 2;
                        self.framebuffer[i + 1] = self.framebuffer[i + 1] / 2;
                        self.framebuffer[i + 2] = self.framebuffer[i + 2] / 2;
                    }
                }
            }
        }
    }

    fn draw_ascii_sprite(
        &mut self,
        dx: i32,
        dy: i32,
        spr: &AsciiSprite,
        flip_x: bool,
        turtle_remap: Option<TurtleId>,
        foot_remap: Option<usize>,
    ) {
        let (t_pri, t_shd) = turtle_remap
            .map(|t| turtle_bandana_colors(t as usize))
            .unwrap_or((MASTER_PALETTE[8], MASTER_PALETTE[9]));
        let (f_pri, f_shd) = foot_remap
            .map(foot_clan_colors)
            .unwrap_or((MASTER_PALETTE[13], MASTER_PALETTE[14]));

        for (ry, row_str) in spr.rows.iter().enumerate() {
            let bytes = row_str.as_bytes();
            for rx in 0..spr.w.min(bytes.len()) {
                let ci = ascii_color_idx(bytes[rx]) as usize;
                if ci == 0 {
                    continue;
                }
                let rgb = match ci {
                    8 => t_pri,
                    9 => t_shd,
                    13 => f_pri,
                    14 => f_shd,
                    _ => MASTER_PALETTE[ci],
                };
                let sx = if flip_x { (spr.w - 1 - rx) as i32 } else { rx as i32 };
                self.put_px(dx + sx, dy + ry as i32, rgb);
            }
        }
    }

    fn draw_text_scaled(&mut self, x: i32, y: i32, text: &str, scale: i32, rgb: [u8; 3]) {
        let adv = 6 * scale;
        for (i, ch) in text.chars().enumerate() {
            let mask = glyph_5x7(ch);
            let bx = x + (i as i32) * adv;
            for (ry, &bits) in mask.iter().enumerate() {
                for rx in 0..5 {
                    if (bits & (0x80 >> rx)) != 0 {
                        self.fill_rect(
                            bx + (rx as i32) * scale,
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

    fn draw_text(&mut self, x: i32, y: i32, text: &str, rgb: [u8; 3]) {
        self.draw_text_scaled(x, y, text, 1, rgb);
    }

    fn draw_text_centered(&mut self, y: i32, text: &str, scale: i32, rgb: [u8; 3]) {
        let w = (text.chars().count() as i32) * 6 * scale;
        self.draw_text_scaled((WIDTH as i32 - w) / 2, y, text, scale, rgb);
    }

    pub fn render(&mut self) {
        self.framebuffer.fill(0);
        for a in (3..self.framebuffer.len()).step_by(4) {
            self.framebuffer[a] = 255;
        }

        match self.state {
            GameState::Attract => {
                self.render_attract();
            }
            GameState::CharacterSelect => {
                self.render_character_select();
            }
            GameState::StageIntro => {
                self.render_stage_background();
                self.render_top_hud();
                self.fill_rect(56, 86, 208, 48, [12, 14, 24]);
                let title = match self.stage {
                    1 => "STAGE 1 - BURNING APARTMENT",
                    2 => "STAGE 2 - NYC STREETS",
                    3 => "STAGE 3 - CITY SEWERS",
                    _ => "STAGE 4 - TECHNODROME",
                };
                self.draw_text_centered(98, title, 1, [255, 224, 56]);
                self.draw_text_centered(114, "COWABUNGA!", 1, [96, 244, 96]);
            }
            GameState::HighScoreEntry => {
                self.render_high_score_entry();
            }
            GameState::Victory => {
                decode_screen_rgba(BG_SKYLINE, &mut self.framebuffer);
                self.fill_rect(14, 10, 292, 68, [10, 14, 30]);
                self.draw_text_centered(16, "SHREDDER DEFEATED!", 2, [255, 228, 56]);
                self.draw_text_centered(42, "APRIL AND SPLINTER ARE SAFE!", 1, [96, 248, 96]);
                self.draw_text_centered(58, "PIZZA PARTY VICTORY! +10000 BONUS", 1, [255, 168, 56]);

                let anim = (self.frame_count / 14) % 2;
                for i in 0..4 {
                    let spr_id = match (i, anim) {
                        (0, 0) => SPR_K_LEO_IDLE,
                        (0, _) => SPR_K_LEO_ATK,
                        (1, _) => SPR_K_MIKE_IDLE,
                        (2, 0) => SPR_K_DON_IDLE,
                        (2, _) => SPR_K_DON_ATK,
                        (3, 0) => SPR_K_RAPH_IDLE,
                        _ => SPR_K_RAPH_ATK,
                    };
                    blit_k_sprite(
                        &mut self.framebuffer,
                        WIDTH,
                        HEIGHT,
                        spr_id,
                        56 + i * 68,
                        170,
                        false,
                        None,
                        None,
                        false,
                    );
                }
                self.fill_rect(36, 184, 248, 30, [10, 14, 30]);
                let p1_score = self.players[0].score;
                self.draw_text_centered(189, &format!("FINAL SCORE {:06}", p1_score), 1, [255, 255, 255]);
                if (self.frame_count / 20) % 2 == 0 {
                    self.draw_text_centered(201, "PRESS START FOR NEXT LOOP", 1, [96, 240, 255]);
                }
            }
            _ => {
                self.render_stage_background();
                self.render_entities_sorted();
                self.render_top_hud();
                if self.state == GameState::StageClear {
                    self.fill_rect(72, 92, 176, 34, [10, 14, 24]);
                    self.draw_text_centered(104, "STAGE CLEAR! +200", 1, [255, 232, 56]);
                } else if self.state == GameState::GameOver {
                    self.fill_rect(86, 94, 148, 32, [10, 10, 18]);
                    self.draw_text_centered(104, "GAME OVER", 2, [244, 52, 52]);
                }
            }
        }
    }

    fn render_stage_background(&mut self) {
        let cam = self.camera_x as i32;
        match self.stage {
            1 => {
                // Stage 1: Authentic Konami Burning Apartment Hallway (scrolled seamlessly)
                decode_screen_scrolled_rgba(
                    BG_STAGE1_FIRE,
                    cam.max(0) as usize,
                    &mut self.framebuffer,
                );
            }
            2 => {
                // Stage 2: Authentic Konami NYC Streets & Storefronts (scrolled seamlessly)
                decode_screen_scrolled_rgba(
                    BG_STAGE2_STREET,
                    cam.max(0) as usize,
                    &mut self.framebuffer,
                );
            }
            3 => {
                // Stage 3: City Sewers — arched tiles & glowing green slime canal
                self.fill_rect(0, 28, WIDTH as i32, 64, [48, 72, 64]);
                for arch in 0..6 {
                    let ax = ((arch * 76 - (cam / 2) % 76) + 76) % 456 - 30;
                    self.fill_rect(ax, 42, 36, 48, [26, 38, 34]);
                }
                self.fill_rect(0, 92, WIDTH as i32, 26, [68, 178, 52]);
                let ripple = (self.frame_count as i32 / 4) % 24;
                for rx in (0..WIDTH as i32).step_by(24) {
                    self.fill_rect((rx + ripple) % WIDTH as i32, 102, 10, 2, [152, 248, 96]);
                }
                self.fill_rect(0, 118, WIDTH as i32, 106, [82, 92, 88]);
            }
            _ => {
                // Stage 4: Technodrome Core — armored bulkheads & cyan energy conduits
                self.fill_rect(0, 28, WIDTH as i32, 90, [74, 62, 112]);
                for p in 0..7 {
                    let px = ((p * 64 - (cam / 2) % 64) + 64) % 448 - 30;
                    self.fill_rect(px, 38, 44, 70, [52, 44, 84]);
                    self.fill_rect(px + 6, 66, 32, 4, [56, 236, 255]);
                }
                self.fill_rect(0, 118, WIDTH as i32, 106, [96, 88, 134]);
                for gy in (132..220).step_by(18) {
                    self.fill_rect(0, gy, WIDTH as i32, 1, [66, 58, 98]);
                }
            }
        }
    }

    fn render_entities_sorted(&mut self) {
        #[derive(Clone, Copy)]
        enum DrawItem {
            Player(usize),
            Enemy(usize),
            Prop(usize),
            Proj(usize),
        }

        let mut list: Vec<(f32, DrawItem)> = Vec::new();
        for i in 0..2 {
            if self.players[i].active {
                list.push((self.players[i].z, DrawItem::Player(i)));
            }
        }
        for (i, e) in self.enemies.iter().enumerate() {
            if e.active {
                list.push((e.z, DrawItem::Enemy(i)));
            }
        }
        for (i, pr) in self.props.iter().enumerate() {
            if pr.active {
                list.push((pr.z, DrawItem::Prop(i)));
            }
        }
        for (i, pj) in self.projectiles.iter().enumerate() {
            if pj.active {
                list.push((pj.z, DrawItem::Proj(i)));
            }
        }
        list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        let cam = self.camera_x;
        for (_, item) in list {
            match item {
                DrawItem::Player(i) => {
                    let p = self.players[i].clone();
                    if p.invuln_timer > 0 && (p.invuln_timer / 2) % 2 == 1 && p.special_timer == 0 {
                        continue;
                    }
                    let sx = (p.x - cam).round() as i32;
                    let sz = p.z.round() as i32;
                    self.draw_oval_shadow(sx, sz, 13, 4);
                    // Authentic Konami 1989 K051960 Turtle sprites!
                    let (spr_id, needs_remap) = if p.hurt_timer > 0 {
                        (SPR_K_LEO_WALK0, p.turtle != TurtleId::Leonardo)
                    } else if p.special_timer > 0 {
                        (SPR_K_LEO_SPIN, p.turtle != TurtleId::Leonardo)
                    } else if p.y_air > 1.0 {
                        let sid = if p.attack_timer > 0 {
                            SPR_K_LEO_JKICK
                        } else {
                            SPR_K_LEO_JUMP
                        };
                        (sid, p.turtle != TurtleId::Leonardo)
                    } else if p.attack_timer > 0 {
                        match p.turtle {
                            TurtleId::Leonardo => (SPR_K_LEO_ATK, false),
                            TurtleId::Michelangelo => (SPR_K_MIKE_IDLE, false),
                            TurtleId::Donatello => (SPR_K_DON_ATK, false),
                            TurtleId::Raphael => (SPR_K_RAPH_ATK, false),
                        }
                    } else if p.walk_anim > 0 {
                        let sid = if (p.walk_anim / 7) % 2 == 1 {
                            SPR_K_LEO_WALK1
                        } else {
                            match p.turtle {
                                TurtleId::Leonardo => SPR_K_LEO_IDLE,
                                TurtleId::Michelangelo => SPR_K_MIKE_IDLE,
                                TurtleId::Donatello => SPR_K_DON_IDLE,
                                TurtleId::Raphael => SPR_K_RAPH_IDLE,
                            }
                        };
                        (sid, sid == SPR_K_LEO_WALK1 && p.turtle != TurtleId::Leonardo)
                    } else {
                        match p.turtle {
                            TurtleId::Leonardo => (SPR_K_LEO_IDLE, false),
                            TurtleId::Michelangelo => (SPR_K_MIKE_IDLE, false),
                            TurtleId::Donatello => (SPR_K_DON_IDLE, false),
                            TurtleId::Raphael => (SPR_K_RAPH_IDLE, false),
                        }
                    };
                    let flip = if p.special_timer > 0 {
                        (p.special_timer / 3) % 2 == 1
                    } else {
                        !p.facing_right
                    };
                    let bandana = if needs_remap {
                        Some(turtle_bandana_colors(p.turtle as usize))
                    } else {
                        None
                    };
                    blit_k_sprite(
                        &mut self.framebuffer,
                        WIDTH,
                        HEIGHT,
                        spr_id,
                        sx,
                        sz - p.y_air.round() as i32 + 2,
                        flip,
                        bandana,
                        None,
                        p.hurt_timer > 0 && (p.hurt_timer / 2) % 2 == 0,
                    );
                }
                DrawItem::Enemy(i) => {
                    let e = self.enemies[i].clone();
                    let sx = (e.x - cam).round() as i32;
                    let sz = e.z.round() as i32;
                    self.draw_oval_shadow(sx, sz, if e.kind.is_boss() { 15 } else { 12 }, 4);
                    match e.kind {
                        EnemyKind::BossRocksteady
                        | EnemyKind::BossBebop
                        | EnemyKind::BossShredder => {
                            // Authentic full-size Konami 1989 K051960 Boss sprites!
                            let spr_id = if e.attack_timer > 0 || e.charge_vx.abs() > 0.5 {
                                SPR_K_ROCKSTEADY_ATK
                            } else if (e.anim / 10) % 2 == 0 {
                                SPR_K_ROCKSTEADY_WALK0
                            } else {
                                SPR_K_ROCKSTEADY_WALK1
                            };
                            let tint = match e.kind {
                                EnemyKind::BossRocksteady => 0,
                                EnemyKind::BossBebop => 1,
                                _ => 3,
                            };
                            blit_k_sprite_tinted(
                                &mut self.framebuffer,
                                WIDTH,
                                HEIGHT,
                                spr_id,
                                sx,
                                sz - e.y_air.round() as i32 + 2,
                                !e.facing_right,
                                None,
                                None,
                                tint,
                                e.hurt_timer > 0 && (e.hurt_timer / 2) % 2 == 0,
                            );
                        }
                        EnemyKind::BossBaxter | EnemyKind::Mouser => {
                            // Authentic Konami 1989 K051960 Roadkill Rodney / Baxter Mech!
                            let tint = if e.kind == EnemyKind::BossBaxter { 2 } else { 0 };
                            blit_k_sprite_tinted(
                                &mut self.framebuffer,
                                WIDTH,
                                HEIGHT,
                                SPR_K_RODNEY,
                                sx,
                                sz - e.y_air.round() as i32 + 2,
                                !e.facing_right,
                                None,
                                None,
                                tint,
                                e.hurt_timer > 0 && (e.hurt_timer / 2) % 2 == 0,
                            );
                        }
                        _ => {
                            // Authentic Konami 1989 K051960 Foot Clan Soldier sprites!
                            let foot_remap = match e.kind {
                                EnemyKind::FootPurple => None,
                                EnemyKind::FootBlueShuriken => Some(foot_clan_colors(1)),
                                EnemyKind::FootYellowBoomerang => Some(foot_clan_colors(2)),
                                _ => Some(foot_clan_colors(3)),
                            };
                            let spr_id = if e.hurt_timer > 0 {
                                SPR_K_FOOT_HURT
                            } else if e.attack_timer > 0 {
                                SPR_K_FOOT_ATK
                            } else if (e.anim / 8) % 2 == 0 {
                                SPR_K_FOOT_WALK0
                            } else {
                                SPR_K_FOOT_WALK1
                            };
                            blit_k_sprite(
                                &mut self.framebuffer,
                                WIDTH,
                                HEIGHT,
                                spr_id,
                                sx,
                                sz - e.y_air.round() as i32 + 2,
                                !e.facing_right,
                                None,
                                foot_remap,
                                e.hurt_timer > 0 && (e.hurt_timer / 2) % 2 == 0,
                            );
                        }
                    }
                }
                DrawItem::Prop(i) => {
                    let pr = self.props[i].clone();
                    let sx = (pr.x - cam).round() as i32;
                    let sz = pr.z.round() as i32;
                    let spr = match pr.kind {
                        PropKind::PizzaBox => &SPR_PIZZA_BOX,
                        PropKind::Barrel => &SPR_BARREL,
                        PropKind::Hydrant => &SPR_HYDRANT,
                    };
                    self.draw_oval_shadow(sx, sz, 7, 2);
                    self.draw_ascii_sprite(
                        sx - (spr.w as i32) / 2,
                        sz - spr.h as i32 + 2,
                        spr,
                        false,
                        None,
                        None,
                    );
                }
                DrawItem::Proj(i) => {
                    let pj = self.projectiles[i].clone();
                    let sx = (pj.x - cam).round() as i32;
                    let sz = pj.z.round() as i32;
                    let spr = match pj.kind {
                        ProjectileKind::Shuriken => &SPR_SHURIKEN,
                        ProjectileKind::Boomerang => &SPR_BOOMERANG,
                        ProjectileKind::LaserBolt => &SPR_LASER_BOLT,
                        ProjectileKind::Fireball => &SPR_FIREBALL,
                        ProjectileKind::RollingProp => &SPR_BARREL,
                    };
                    self.draw_ascii_sprite(
                        sx - (spr.w as i32) / 2,
                        sz - 14 - (spr.h as i32) / 2,
                        spr,
                        pj.vx < 0.0,
                        None,
                        None,
                    );
                }
            }
        }

        let sparks = self.sparks.clone();
        for sp in &sparks {
            let sx = (sp.x - cam).round() as i32 - 10;
            self.draw_text(sx, sp.y.round() as i32, sp.text, sp.color);
        }
    }

    fn render_top_hud(&mut self) {
        self.fill_rect(0, 0, WIDTH as i32, 28, [10, 12, 22]);
        self.fill_rect(0, 27, WIDTH as i32, 1, [64, 80, 120]);

        // P1 Portrait, Name, Score, Lives & Segmented Health Bar
        let p1 = self.players[0].clone();
        self.draw_ascii_sprite(4, 3, &SPR_HUD_PORTRAIT, false, Some(p1.turtle), None);
        let (p1_col, _) = turtle_bandana_colors(p1.turtle as usize);
        self.draw_text(23, 3, &format!("{}x{}", p1.turtle.short_tag(), p1.lives.max(0)), p1_col);
        self.draw_text(70, 3, &format!("{:05}", p1.score), [255, 255, 255]);
        self.draw_health_bar(23, 14, p1.hp, PLAYER_MAX_HP, [252, 212, 36]);

        // Center Stage / Boss Health Bar
        if let Some(boss) = self.enemies.iter().find(|e| e.active && e.kind.is_boss()).cloned() {
            self.draw_text_centered(3, boss.kind.boss_title(), 1, [255, 92, 92]);
            self.draw_health_bar(124, 14, boss.hp, boss.max_hp, [244, 68, 68]);
        } else {
            self.draw_text_centered(4, &format!("STG {}", self.stage), 1, [96, 240, 255]);
            let mode = if self.free_play {
                "FREE".to_string()
            } else {
                format!("CR{:02}", self.credits)
            };
            self.draw_text_centered(15, &mode, 1, [120, 244, 120]);
        }

        // P2 Portrait or Press 2P Start
        let p2 = self.players[1].clone();
        if p2.active {
            self.draw_ascii_sprite(216, 3, &SPR_HUD_PORTRAIT, false, Some(p2.turtle), None);
            let (p2_col, _) = turtle_bandana_colors(p2.turtle as usize);
            self.draw_text(235, 3, &format!("{}x{}", p2.turtle.short_tag(), p2.lives.max(0)), p2_col);
            self.draw_text(282, 3, &format!("{:05}", p2.score), [255, 255, 255]);
            self.draw_health_bar(235, 14, p2.hp, PLAYER_MAX_HP, [252, 212, 36]);
        } else if (self.frame_count / 24) % 2 == 0 {
            self.draw_text(224, 10, "2P PRESS START", [255, 180, 56]);
        }

        // Flashing "GO ->" arrow when wave clears!
        if self.go_arrow_timer > 0 && (self.go_arrow_timer / 8) % 2 == 0 {
            self.fill_rect(266, 36, 48, 15, [12, 16, 28]);
            self.draw_text(271, 40, "GO >>", [255, 232, 48]);
        }
    }

    fn draw_health_bar(&mut self, x: i32, y: i32, hp: i32, max_hp: i32, rgb: [u8; 3]) {
        let segs = 12;
        let filled = ((hp.max(0) * segs + max_hp - 1) / max_hp.max(1)).clamp(0, segs);
        for s in 0..segs {
            let col = if s < filled { rgb } else { [46, 26, 30] };
            self.fill_rect(x + s * 6, y, 5, 8, col);
        }
    }

    fn render_character_select(&mut self) {
        self.fill_rect(0, 0, WIDTH as i32, HEIGHT as i32, [14, 20, 38]);
        self.draw_text_centered(12, "SELECT YOUR TURTLE", 2, [96, 248, 96]);

        for i in 0..4 {
            let t = TurtleId::from_index(i);
            let bx = 14 + (i as i32) * 74;
            let by = 44;
            let (pri, shd) = turtle_bandana_colors(i);
            let p1_here = self.players[0].turtle == t;
            let p2_here = self.two_player && self.players[1].turtle == t;

            let border = if p1_here || p2_here { [255, 236, 56] } else { shd };
            self.fill_rect(bx, by, 68, 118, border);
            self.fill_rect(bx + 2, by + 2, 64, 114, [20, 26, 46]);

            let card_spr = match t {
                TurtleId::Leonardo => SPR_K_LEO_IDLE,
                TurtleId::Michelangelo => SPR_K_MIKE_IDLE,
                TurtleId::Donatello => SPR_K_DON_IDLE,
                TurtleId::Raphael => SPR_K_RAPH_IDLE,
            };
            blit_k_sprite(
                &mut self.framebuffer,
                WIDTH,
                HEIGHT,
                card_spr,
                bx + 34,
                by + 64,
                false,
                None,
                None,
                false,
            );
            self.draw_text(bx + 6, by + 68, t.short_tag(), pri);
            self.draw_text(bx + 6, by + 80, t.weapon_name(), [220, 228, 240]);

            if p1_here {
                let tag = if self.players[0].locked_select { "1P OK!" } else { "< 1P >" };
                self.draw_text(bx + 14, by + 94, tag, [64, 220, 255]);
            }
            if p2_here {
                let tag = if self.players[1].locked_select { "2P OK!" } else { "< 2P >" };
                self.draw_text(bx + 14, by + 105, tag, [255, 168, 48]);
            }
        }

        self.draw_text_centered(
            180,
            &format!("TIME {:02} - ATTACK OR START TO CONFIRM", self.select_timer / 60 + 1),
            1,
            [255, 232, 64],
        );
    }

    fn render_attract(&mut self) {
        // Authentic 5-phase Konami TMNT Arcade Attract Sequence — ZERO company/copyright/year!
        // Phase 0 (0..240):    Clean Konami Title Screen (green/red TMNT logo on royal blue)
        // Phase 1 (240..420):  Moonlit NYC Skyline -> 4-Panel Turtle Power Splash
        // Phase 2 (420..660):  Authentic Konami Turtle Bio Profile (Leonardo)
        // Phase 3 (660..960):  Live Animated NYC Street Brawl AI Demo
        // Phase 4 (960..1200): Authentic Konami Green Best 10 Players High Score Screen
        let cycle = self.frame_count % 1200;

        if cycle < 240 {
            decode_screen_rgba(BG_TITLE_CLEAN, &mut self.framebuffer);
            // Animated 4 real Konami K051960 Turtles beneath the clean Konami logo
            let pose_phase = (self.frame_count / 16) % 2;
            for i in 0..4 {
                let tx = 52 + (i as i32) * 72;
                let spr_id = match (i, pose_phase) {
                    (0, 0) => SPR_K_LEO_IDLE,
                    (0, _) => SPR_K_LEO_ATK,
                    (1, _) => SPR_K_MIKE_IDLE,
                    (2, 0) => SPR_K_DON_IDLE,
                    (2, _) => SPR_K_DON_ATK,
                    (3, 0) => SPR_K_RAPH_IDLE,
                    _ => SPR_K_RAPH_ATK,
                };
                blit_k_sprite(
                    &mut self.framebuffer,
                    WIDTH,
                    HEIGHT,
                    spr_id,
                    tx,
                    182,
                    false,
                    None,
                    None,
                    false,
                );
            }
        } else if cycle < 330 {
            decode_screen_rgba(BG_SKYLINE, &mut self.framebuffer);
            self.draw_text_centered(14, "NEW YORK CITY - TONIGHT", 1, [255, 228, 72]);
        } else if cycle < 420 {
            decode_screen_rgba(BG_TURTLE_POWER, &mut self.framebuffer);
        } else if cycle < 660 {
            decode_screen_rgba(BG_PROFILE_LEO, &mut self.framebuffer);
        } else if cycle < 960 {
            // Live Animated Stage 1 Burning Building AI Demo with real Konami K051960 sprites!
            let t = (cycle - 660) as i32;
            decode_screen_scrolled_rgba(BG_STAGE1_FIRE, (t as usize) % WIDTH, &mut self.framebuffer);

            let beat = (t / 14) % 6;
            let leo_x = 70 + ((t / 2) % 72);
            let mike_x = 54 + ((t / 3) % 56);
            let foot1_x = (leo_x + 48).min(248);
            let foot2_x = (mike_x + 56).min(260);
            let mouser_x = 278 - ((t * 3 / 2) % 190);

            let leo_atk = beat == 2 || beat == 3;
            let mike_jump = beat == 4;
            let leo_spr = if leo_atk {
                SPR_K_LEO_ATK
            } else if (t / 8) % 2 == 0 {
                SPR_K_LEO_IDLE
            } else {
                SPR_K_LEO_WALK1
            };
            let (mike_spr, mike_remap) = if mike_jump {
                (SPR_K_LEO_JKICK, Some(turtle_bandana_colors(1)))
            } else if (t / 8) % 2 == 0 {
                (SPR_K_MIKE_IDLE, None)
            } else {
                (SPR_K_LEO_WALK1, Some(turtle_bandana_colors(1)))
            };
            let foot1_spr = if leo_atk {
                SPR_K_FOOT_HURT
            } else if (t / 10) % 2 == 0 {
                SPR_K_FOOT_WALK0
            } else {
                SPR_K_FOOT_ATK
            };
            let foot2_spr = if mike_jump {
                SPR_K_FOOT_HURT
            } else if (t / 10) % 2 == 0 {
                SPR_K_FOOT_WALK1
            } else {
                SPR_K_FOOT_WALK0
            };
            let mouser_spr = if (t / 8) % 2 == 0 { &SPR_MOUSER_0 } else { &SPR_MOUSER_1 };

            blit_k_sprite(&mut self.framebuffer, WIDTH, HEIGHT, leo_spr, leo_x, 152, false, None, None, false);
            blit_k_sprite(&mut self.framebuffer, WIDTH, HEIGHT, foot1_spr, foot1_x, 152, true, None, None, leo_atk);
            blit_k_sprite(
                &mut self.framebuffer,
                WIDTH,
                HEIGHT,
                mike_spr,
                mike_x,
                if mike_jump { 164 } else { 182 },
                false,
                mike_remap,
                None,
                false,
            );
            blit_k_sprite(
                &mut self.framebuffer,
                WIDTH,
                HEIGHT,
                foot2_spr,
                foot2_x,
                182,
                true,
                None,
                Some(foot_clan_colors(1)),
                mike_jump,
            );
            self.draw_ascii_sprite(mouser_x, 168, mouser_spr, true, None, None);

            if leo_atk {
                self.draw_text(foot1_x - 10, 96, "POW!", [255, 232, 56]);
            }
            if mike_jump {
                self.draw_text(foot2_x - 12, 124, "WHAM!", [255, 128, 48]);
            }

            self.fill_rect(74, 6, 172, 16, [12, 18, 34]);
            self.draw_text_centered(10, "DEMO PLAY - BURNING BUILDING", 1, [88, 240, 255]);
        } else if cycle < 1080 {
            decode_screen_rgba(BG_HIGH_SCORES, &mut self.framebuffer);
        } else if cycle < 1140 {
            decode_screen_rgba(BG_INTRO_SPLINTER, &mut self.framebuffer);
        } else {
            decode_screen_rgba(BG_INTRO_ROOFTOP, &mut self.framebuffer);
        }

        // Clean bottom prompt pill (always readable over any Konami backdrop)
        self.fill_rect(64, 188, 192, 30, [8, 12, 22]);
        if (self.frame_count / 24) % 2 == 0 {
            let prompt = if self.free_play || self.credits > 0 {
                "PRESS 1P OR 2P START"
            } else {
                "INSERT COIN"
            };
            self.draw_text_centered(192, prompt, 1, [255, 224, 56]);
        }

        let mode = if self.free_play {
            "FREE PLAY".to_string()
        } else {
            format!("CREDIT {:02}", self.credits)
        };
        self.draw_text_centered(205, &mode, 1, [96, 248, 120]);
    }

    fn render_high_score_entry(&mut self) {
        self.fill_rect(0, 0, WIDTH as i32, HEIGHT as i32, [12, 16, 30]);
        self.draw_text_centered(42, "COWABUNGA HIGH SCORE!", 2, [255, 228, 56]);
        self.draw_text_centered(76, "ENTER YOUR INITIALS", 1, [96, 240, 255]);
        for i in 0..3 {
            let x = 122 + (i as i32) * 28;
            let col = if i == self.hs_cursor {
                [108, 252, 88]
            } else {
                [255, 255, 255]
            };
            self.draw_text_scaled(x, 106, &self.hs_initials[i].to_string(), 3, col);
        }
        self.draw_text_centered(156, "ATTACK TO CONFIRM", 1, [255, 180, 56]);
    }
}

impl Default for TmntGame {
    fn default() -> Self {
        Self::new(true)
    }
}

#[inline]
fn x_in(x: i32) -> bool {
    (0..WIDTH as i32).contains(&x)
}

#[inline]
fn y_in(y: i32) -> bool {
    (0..HEIGHT as i32).contains(&y)
}
