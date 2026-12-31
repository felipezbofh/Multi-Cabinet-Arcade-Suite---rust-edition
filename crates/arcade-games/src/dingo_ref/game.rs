//! Full Dingo Dash simulation & 960x540 photorealistic software renderer.

use arcade_core::{Canvas, Color};

use super::assets::*;
use super::audio::DingoMixer;
use super::level::{
    build_biome, spawn_boss, BiomeData, BiomeId, Boss, EnemyKind, FoodKind, Particle, Projectile,
    ARENA_LEFT_X, ARENA_RIGHT_X, BOSS_TRIGGER_X, LEVEL_FLOOR_Y,
};
use super::physics::{
    aabb_overlap, resolve_enemy_wall_bounce, resolve_solid_x, resolve_solid_y, PhysicsBody,
    TileKind, Vec2,
};

pub const VIEW_W: usize = 960;
pub const VIEW_H: usize = 540;

pub const MAX_HP: i32 = 5;
pub const MAX_ZOOMIES: f32 = 100.0;
pub const DASH_COST: f32 = 35.0;
pub const DASH_DURATION: f32 = 0.22;
pub const DASH_SPEED: f32 = 780.0;
pub const COYOTE_TIME: f32 = 0.12;
pub const JUMP_BUFFER_TIME: f32 = 0.12;
pub const MOVE_SPEED: f32 = 320.0;
pub const JUMP_SPEED: f32 = 640.0;
pub const GRAVITY: f32 = 1480.0;
pub const WALL_SLIDE_SPEED: f32 = -135.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Menu,
    BiomeIntro,
    Playing,
    BossFight,
    GameOver,
    Victory,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DingoInput {
    pub move_x: f32,
    pub jump_pressed: bool,
    pub jump_released: bool,
    pub drop_through: bool,
    pub bite_pressed: bool,
    pub dash_pressed: bool,
    pub scent_held: bool,
    pub bark_pressed: bool,
    pub start_pressed: bool,
}

fn resolve_boss_arena_bounds(
    pos_x: &mut f32,
    dir: &mut f32,
    vel_x: &mut f32,
    min_x: f32,
    max_x: f32,
) -> bool {
    if *pos_x <= min_x {
        *pos_x = min_x;
        if *dir < 0.0 || *vel_x < 0.0 {
            *dir = 1.0;
            *vel_x = 0.0;
            return true;
        }
    } else if *pos_x >= max_x {
        *pos_x = max_x;
        if *dir > 0.0 || *vel_x > 0.0 {
            *dir = -1.0;
            *vel_x = 0.0;
            return true;
        }
    }
    false
}

fn choose_boss_dir(bpos_x: f32, ppos_x: f32, current_dir: f32, min_x: f32, max_x: f32) -> f32 {
    if bpos_x <= min_x + 32.0 {
        1.0
    } else if bpos_x >= max_x - 32.0 {
        -1.0
    } else if (ppos_x - bpos_x).abs() > 48.0 {
        if ppos_x < bpos_x { -1.0 } else { 1.0 }
    } else {
        current_dir
    }
}

pub struct PlayerState {
    pub pos: Vec2,
    pub vel: Vec2,
    pub half: Vec2,
    pub body: PhysicsBody,
    pub hp: i32,
    pub zoomies: f32,
    pub facing: f32,
    pub coyote_timer: f32,
    pub jump_buffer: f32,
    pub dash_timer: f32,
    pub dash_cooldown: f32,
    pub bite_timer: f32,
    pub bite_cooldown: f32,
    pub bark_cooldown: f32,
    pub invuln_timer: f32,
    pub hit_flash: f32,
    pub step_timer: f32,
    pub squash: Vec2,
    pub run_phase: f32,
    pub wall_kick_lock: f32,
    pub was_grounded: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            pos: Vec2::new(80.0, LEVEL_FLOOR_Y + 42.0),
            vel: Vec2::ZERO,
            half: Vec2::new(22.0, 22.0),
            body: PhysicsBody::default(),
            hp: MAX_HP,
            zoomies: 50.0,
            facing: 1.0,
            coyote_timer: 0.0,
            jump_buffer: 0.0,
            dash_timer: 0.0,
            dash_cooldown: 0.0,
            bite_timer: 0.0,
            bite_cooldown: 0.0,
            bark_cooldown: 0.0,
            invuln_timer: 0.0,
            hit_flash: 0.0,
            step_timer: 0.0,
            squash: Vec2::new(1.0, 1.0),
            run_phase: 0.0,
            wall_kick_lock: 0.0,
            was_grounded: false,
        }
    }
}

impl PlayerState {
    #[inline]
    pub fn is_dashing(&self) -> bool {
        self.dash_timer > 0.0
    }

    #[inline]
    pub fn is_biting(&self) -> bool {
        self.bite_timer > 0.0
    }

    #[inline]
    pub fn bite_hitbox(&self) -> (Vec2, Vec2) {
        (
            Vec2::new(self.pos.x + self.facing * 42.0, self.pos.y + 2.0),
            Vec2::new(34.0, 26.0),
        )
    }

    pub fn try_spend_zoomies(&mut self, cost: f32) -> bool {
        if self.zoomies >= cost {
            self.zoomies = (self.zoomies - cost).clamp(0.0, MAX_ZOOMIES);
            true
        } else {
            false
        }
    }
}

pub struct DingoGame {
    pub state: GameState,
    pub biome: BiomeId,
    pub score: u64,
    pub high_score: u64,
    pub food_eaten: u32,
    pub bosses_defeated: u32,

    pub player: PlayerState,
    pub level: BiomeData,
    pub boss: Option<Boss>,
    pub projectiles: Vec<Projectile>,
    pub particles: Vec<Particle>,
    pub arena_gate_active: bool,

    pub time: f32,
    pub intro_timer: f32,
    pub hit_stop: f32,
    pub shake_trauma: f32,
    pub cam_x: f32,
    pub cam_y: f32,
    pub scent_active: bool,
    pub scent_blend: f32,
    pub ambient_timer: f32,
    pub alert_text: &'static str,
    pub alert_side: f32,
    pub alert_timer: f32,
    pub pending_rumble: Option<(f32, f32, u32)>,

    mixer: DingoMixer,
    rng_state: u64,
}

impl Default for DingoGame {
    fn default() -> Self {
        Self::new()
    }
}

impl DingoGame {
    pub fn new() -> Self {
        let biome = BiomeId::CoastalForest;
        let mut g = Self {
            state: GameState::Menu,
            biome,
            score: 0,
            high_score: 0,
            food_eaten: 0,
            bosses_defeated: 0,
            player: PlayerState::default(),
            level: build_biome(biome),
            boss: None,
            projectiles: Vec::new(),
            particles: Vec::new(),
            arena_gate_active: false,
            time: 0.0,
            intro_timer: 0.0,
            hit_stop: 0.0,
            shake_trauma: 0.0,
            cam_x: 320.0,
            cam_y: 20.0,
            scent_active: false,
            scent_blend: 0.0,
            ambient_timer: 0.0,
            alert_text: "",
            alert_side: 0.0,
            alert_timer: 0.0,
            pending_rumble: None,
            mixer: DingoMixer::new(),
            rng_state: 0xC057_A1F0_2E57_0001,
        };
        g.mixer.set_music(SND_MUSIC_MENU);
        g
    }

    pub fn reset(&mut self) {
        let hi = self.high_score;
        *self = Self::new();
        self.high_score = hi;
    }

    #[inline]
    fn rand_f32(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng_state >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn add_score(&mut self, pts: u64) {
        self.score = self.score.saturating_add(pts);
        if self.score > self.high_score {
            self.high_score = self.score;
        }
    }

    fn add_shake(&mut self, amount: f32) {
        self.shake_trauma = (self.shake_trauma + amount).clamp(0.0, 1.0);
    }

    fn spawn_burst(&mut self, pos: Vec2, color: (u8, u8, u8), count: u32, speed: f32, size: f32) {
        for _ in 0..count {
            if self.particles.len() >= 180 {
                break;
            }
            let ang = self.rand_f32() * std::f32::consts::TAU;
            let spd = speed * (0.35 + self.rand_f32() * 0.85);
            let max_life = 0.25 + self.rand_f32() * 0.35;
            self.particles.push(Particle {
                pos,
                vel: Vec2::new(ang.cos() * spd, ang.sin() * spd + 40.0),
                life: max_life,
                max_life,
                gravity: 340.0,
                size,
                color,
            });
        }
    }

    fn start_biome(&mut self, biome: BiomeId, reset_run: bool) {
        if reset_run {
            self.score = 0;
            self.food_eaten = 0;
            self.bosses_defeated = 0;
        }
        self.biome = biome;
        self.level = build_biome(biome);
        self.player = PlayerState::default();
        self.boss = None;
        self.projectiles.clear();
        self.particles.clear();
        self.arena_gate_active = false;
        self.hit_stop = 0.0;
        self.shake_trauma = 0.0;
        self.alert_timer = 0.0;
        self.alert_side = 0.0;
        self.cam_x = 320.0;
        self.cam_y = 20.0;
        self.intro_timer = 1.1;
        self.state = GameState::BiomeIntro;
        self.mixer.set_music(biome.music_snd());
    }

    fn damage_player(&mut self, damage: i32, knockback: Vec2) {
        if self.player.invuln_timer > 0.0 {
            return;
        }
        self.player.hp = (self.player.hp - damage).max(0);
        self.player.invuln_timer = 1.05;
        self.player.hit_flash = 0.16;
        self.player.squash = Vec2::new(1.32, 0.72);
        self.player.vel = knockback;
        self.hit_stop = 0.04;
        self.add_shake(0.45);
        self.pending_rumble = Some((0.7, 0.4, 140));
        self.mixer.play_sfx(SND_SFX_HIT, true, 0.72);
        self.spawn_burst(self.player.pos, (255, 89, 56), 14, 240.0, 6.0);
        if self.player.hp <= 0 {
            self.state = GameState::GameOver;
        }
    }

    pub fn step(&mut self, dt: f32, inp: DingoInput, sample_rate: u32, pcm_out: &mut Vec<f32>) {
        let dt = dt.clamp(0.0, 0.04);
        self.time += dt;
        self.pending_rumble = None;

        // Ambient particles & particle decay run during active views
        if matches!(self.state, GameState::Playing | GameState::BossFight) {
            self.update_particles(dt);
        }

        match self.state {
            GameState::Menu => {
                if inp.start_pressed {
                    self.start_biome(BiomeId::CoastalForest, true);
                }
            }
            GameState::BiomeIntro => {
                self.intro_timer -= dt;
                if self.intro_timer <= 0.0 || inp.jump_pressed || inp.start_pressed {
                    self.state = GameState::Playing;
                }
            }
            GameState::Playing | GameState::BossFight => {
                self.update_gameplay(dt, inp);
            }
            GameState::GameOver | GameState::Victory => {
                if inp.start_pressed || inp.jump_pressed {
                    self.state = GameState::Menu;
                    self.biome = BiomeId::CoastalForest;
                    self.mixer.set_music(SND_MUSIC_MENU);
                }
            }
        }

        self.update_camera(dt);
        self.mixer.render_frame(sample_rate, dt, pcm_out);
    }

    fn update_gameplay(&mut self, dt: f32, inp: DingoInput) {
        if self.hit_stop > 0.0 {
            self.hit_stop = (self.hit_stop - dt).max(0.0);
            return;
        }

        // Update moving Road Trains & Sydney Delivery Trucks first so player riding check sees current velocity
        for e in &mut self.level.enemies {
            if !e.alive || !matches!(e.kind, EnemyKind::RoadTrain | EnemyKind::DeliveryTruck) {
                continue;
            }
            e.pos.x += e.vx * dt;
            if e.pos.x < e.min_x {
                e.pos.x = e.min_x;
                e.vx = e.vx.abs();
                e.dir = 1.0;
            } else if e.pos.x > e.max_x {
                e.pos.x = e.max_x;
                e.vx = -e.vx.abs();
                e.dir = -1.0;
            }
        }

        // Scent sense blend
        self.scent_active = inp.scent_held;
        let target_blend = if inp.scent_held { 1.0 } else { 0.0 };
        self.scent_blend += (target_blend - self.scent_blend) * (dt * 8.0).min(1.0);

        // Player timers
        self.player.coyote_timer = if self.player.body.grounded {
            COYOTE_TIME
        } else {
            (self.player.coyote_timer - dt).max(0.0)
        };
        self.player.jump_buffer = if inp.jump_pressed {
            JUMP_BUFFER_TIME
        } else {
            (self.player.jump_buffer - dt).max(0.0)
        };
        self.player.dash_cooldown = (self.player.dash_cooldown - dt).max(0.0);
        self.player.bite_timer = (self.player.bite_timer - dt).max(0.0);
        self.player.bite_cooldown = (self.player.bite_cooldown - dt).max(0.0);
        self.player.bark_cooldown = (self.player.bark_cooldown - dt).max(0.0);
        self.player.invuln_timer = (self.player.invuln_timer - dt).max(0.0);
        self.player.hit_flash = (self.player.hit_flash - dt).max(0.0);
        self.player.wall_kick_lock = (self.player.wall_kick_lock - dt).max(0.0);
        self.player.zoomies = (self.player.zoomies + dt * 4.0).min(MAX_ZOOMIES);

        if inp.move_x.abs() > 0.05 && self.player.wall_kick_lock <= 0.0 {
            self.player.facing = inp.move_x.signum();
        }

        // Attack 1: Bite Slash (melee snap, 0 Zoomies cost)
        if inp.bite_pressed && self.player.bite_cooldown <= 0.0 && !self.player.is_dashing() {
            self.player.bite_timer = 0.15;
            self.player.bite_cooldown = 0.24;
            self.player.squash = Vec2::new(1.26, 0.84);
            if self.player.body.grounded {
                self.player.vel.x += self.player.facing * 120.0;
            }
            self.mixer.play_sfx(SND_SFX_BARK, true, 0.65);
            let (bpos, _) = self.player.bite_hitbox();
            self.spawn_burst(bpos, (255, 240, 178), 7, 165.0, 4.5);
        }

        // Attack 2: Sonic Bark Wave (ranged projectile, 0 Zoomies cost)
        if inp.bark_pressed && self.player.bark_cooldown <= 0.0 {
            self.player.bark_cooldown = 0.42;
            self.mixer.play_sfx(SND_SFX_BARK, true, 0.78);
            let spawn_pos = Vec2::new(self.player.pos.x + self.player.facing * 30.0, self.player.pos.y + 6.0);
            self.spawn_burst(spawn_pos, (255, 232, 118), 8, 170.0, 4.5);
            self.projectiles.push(Projectile {
                pos: spawn_pos,
                vel: Vec2::new(self.player.facing * 480.0, 0.0),
                half: Vec2::new(20.0, 22.0),
                life: 0.55,
                damage: 1,
                soft_glow: true,
                from_player: true,
                color: (255, 228, 96),
            });
        }

        // Zoomies dash
        if inp.dash_pressed
            && self.player.dash_cooldown <= 0.0
            && self.player.dash_timer <= 0.0
            && self.player.try_spend_zoomies(DASH_COST)
        {
            self.player.dash_timer = DASH_DURATION;
            self.player.dash_cooldown = 0.28;
            self.player.invuln_timer = self.player.invuln_timer.max(DASH_DURATION + 0.08);
            self.player.squash = Vec2::new(1.38, 0.72);
            self.player.vel.x = self.player.facing * DASH_SPEED;
            self.player.vel.y = 0.0;
            self.mixer.play_sfx(SND_SFX_DASH, true, 0.75);
            self.add_shake(0.18);
            self.pending_rumble = Some((0.25, 0.45, 90));
            let bpos = Vec2::new(self.player.pos.x - self.player.facing * 18.0, self.player.pos.y - 6.0);
            self.spawn_burst(bpos, (255, 214, 87), 14, 220.0, 6.0);
        }

        // Horizontal / vertical motion
        if self.player.dash_timer > 0.0 {
            self.player.dash_timer = (self.player.dash_timer - dt).max(0.0);
            self.player.vel.x = self.player.facing * DASH_SPEED;
            self.player.vel.y = 0.0;
            if ((self.time * 60.0) as u32) % 2 == 0 {
                let bpos = Vec2::new(self.player.pos.x - self.player.facing * 20.0, self.player.pos.y - 10.0);
                self.spawn_burst(bpos, (255, 209, 76), 2, 90.0, 5.5);
            }
        } else {
            if self.player.wall_kick_lock <= 0.0 {
                let target_vx = inp.move_x * MOVE_SPEED;
                let accel = if self.player.body.grounded { 2600.0 } else { 1750.0 };
                let delta = (target_vx - self.player.vel.x).clamp(-accel * dt, accel * dt);
                self.player.vel.x += delta;
            }
            self.player.vel.y -= GRAVITY * dt;
            let touching_wall = self.player.body.wall_left || self.player.body.wall_right;
            if !self.player.body.grounded && touching_wall && self.player.vel.y < WALL_SLIDE_SPEED {
                self.player.vel.y = WALL_SLIDE_SPEED;
            }
        }

        // Jump (coyote + buffer) & wall-kick
        if self.player.jump_buffer > 0.0 {
            if self.player.coyote_timer > 0.0 {
                self.player.vel.y = JUMP_SPEED;
                self.player.body.grounded = false;
                self.player.coyote_timer = 0.0;
                self.player.jump_buffer = 0.0;
                self.player.squash = Vec2::new(0.76, 1.32);
                self.mixer.play_sfx(SND_SFX_JUMP, true, 0.65);
                let bpos = Vec2::new(self.player.pos.x, self.player.pos.y - 18.0);
                self.spawn_burst(bpos, (220, 184, 138), 7, 120.0, 4.5);
            } else if self.player.body.wall_left || self.player.body.wall_right {
                let kick_dir = if self.player.body.wall_left { 1.0 } else { -1.0 };
                self.player.vel.x = kick_dir * MOVE_SPEED * 1.05;
                self.player.vel.y = JUMP_SPEED * 1.02;
                self.player.facing = kick_dir;
                self.player.wall_kick_lock = 0.12;
                self.player.jump_buffer = 0.0;
                self.player.squash = Vec2::new(0.78, 1.28);
                self.mixer.play_sfx(SND_SFX_JUMP, true, 0.65);
            }
        }

        if inp.jump_released && self.player.vel.y > 0.0 {
            self.player.vel.y *= 0.5;
        }

        // Collect solid geometry + smash breakable fences during dash
        let mut solids: Vec<(Vec2, Vec2, TileKind)> = Vec::with_capacity(self.level.solids.len() + 8);
        for s in &self.level.solids {
            solids.push((s.pos, Vec2::new(s.size.x * 0.5, s.size.y * 0.5), s.kind));
        }
        if self.arena_gate_active {
            solids.push((Vec2::new(ARENA_LEFT_X - 18.0, LEVEL_FLOOR_Y + 320.0), Vec2::new(21.0, 320.0), TileKind::Wall));
        }

        let probe_pos = Vec2::new(self.player.pos.x + self.player.vel.x * dt, self.player.pos.y);
        let probe_half = Vec2::new(self.player.half.x + 8.0, self.player.half.y + 8.0);
        let dashing = self.player.is_dashing();
        let biting = self.player.is_biting();
        let (bite_pos, bite_half) = self.player.bite_hitbox();
        let mut fence_bursts = Vec::new();
        for f in &mut self.level.fences {
            if f.broken {
                continue;
            }
            if (dashing && aabb_overlap(probe_pos, probe_half, f.pos, f.half))
                || (biting && aabb_overlap(bite_pos, bite_half, f.pos, f.half))
            {
                f.broken = true;
                fence_bursts.push(f.pos);
                continue;
            }
            solids.push((f.pos, f.half, TileKind::Wall));
        }
        if !fence_bursts.is_empty() {
            self.hit_stop = 0.04;
            self.add_shake(0.32);
            self.mixer.play_sfx(SND_SFX_HIT, true, 0.72);
            self.pending_rumble = Some((0.5, 0.3, 100));
            for fp in fence_bursts {
                self.spawn_burst(fp, (173, 112, 56), 18, 280.0, 7.0);
            }
        }

        // Moving platforms (Road Trains & Sydney Delivery Trucks)
        let mut ride_vx = 0.0f32;
        for e in &self.level.enemies {
            if !e.alive || !matches!(e.kind, EnemyKind::RoadTrain | EnemyKind::DeliveryTruck) {
                continue;
            }
            solids.push((e.pos, e.half, TileKind::OneWayPlatform));
            let top = e.pos.y + e.half.y;
            if self.player.body.grounded
                && (self.player.pos.y - self.player.half.y - top).abs() < 8.0
                && (self.player.pos.x - e.pos.x).abs() < (self.player.half.x + e.half.x)
            {
                ride_vx = e.vx;
            }
        }

        // Resolve X then Y
        let prev_y = self.player.pos.y;
        self.player.pos.x += (self.player.vel.x + ride_vx) * dt;
        resolve_solid_x(&mut self.player.pos, &mut self.player.vel, self.player.half, &mut self.player.body, &solids);
        self.player.pos.y += self.player.vel.y * dt;
        resolve_solid_y(
            &mut self.player.pos,
            prev_y,
            &mut self.player.vel,
            self.player.half,
            &mut self.player.body,
            inp.drop_through,
            &solids,
        );

        if self.player.pos.y < LEVEL_FLOOR_Y - 120.0 {
            self.player.pos.y = LEVEL_FLOOR_Y + 80.0;
            self.player.vel.y = 0.0;
        }

        if self.player.body.grounded && !self.player.was_grounded {
            self.player.squash = Vec2::new(1.28, 0.76);
            let bpos = Vec2::new(self.player.pos.x, self.player.pos.y - 18.0);
            self.spawn_burst(bpos, (209, 158, 107), 6, 110.0, 4.5);
        }
        self.player.was_grounded = self.player.body.grounded;

        if self.player.body.grounded && self.player.vel.x.abs() > 45.0 {
            self.player.run_phase += dt * (self.player.vel.x.abs() * 0.045);
            self.player.step_timer -= dt;
            if self.player.step_timer <= 0.0 {
                self.player.step_timer = 0.24;
                self.mixer.play_sfx(SND_SFX_STEP, true, 0.35);
            }
        } else {
            self.player.step_timer = 0.08;
        }

        let k = (dt * 12.0).min(1.0);
        self.player.squash.x += (1.0 - self.player.squash.x) * k;
        self.player.squash.y += (1.0 - self.player.squash.y) * k;

        // Trigger boss fight when reaching arena
        if self.state == GameState::Playing && self.player.pos.x >= BOSS_TRIGGER_X {
            self.state = GameState::BossFight;
            self.arena_gate_active = true;
            self.player.pos.x = self.player.pos.x.max(ARENA_LEFT_X + 36.0);
            self.boss = Some(spawn_boss(self.biome));
            self.mixer.set_music(SND_MUSIC_BOSS);
        }

        // Collectibles
        self.update_food(dt);

        // Enemies (with solid wall bounce for grounded wildlife)
        let walls: Vec<(Vec2, Vec2)> = solids
            .iter()
            .filter(|(_, _, kind)| matches!(kind, TileKind::Wall | TileKind::ClimbWall))
            .map(|(p, h, _)| (*p, *h))
            .collect();
        self.update_enemies(dt, &walls);

        // Projectiles
        self.update_projectiles(dt, &walls);

        // Boss fight logic
        if self.state == GameState::BossFight {
            self.update_boss(dt);
        }
    }

    fn update_food(&mut self, dt: f32) {
        let ppos = self.player.pos;
        let phalf = self.player.half;
        let mut gained = Vec::new();
        for f in &mut self.level.food {
            if !f.alive {
                continue;
            }
            match f.kind {
                FoodKind::Rabbit => {
                    let dist = ppos.x - f.pos.x;
                    if dist.abs() < 240.0 {
                        f.dir = if dist >= 0.0 { -1.0 } else { 1.0 };
                        f.pos.x += f.dir * 165.0 * dt;
                        f.hop_timer += dt * 11.0;
                        f.pos.y = f.base_y + f.hop_timer.sin().abs() * 14.0;
                    } else {
                        f.pos.x += f.dir * 28.0 * dt;
                        if (f.pos.x - f.base_x).abs() > 75.0 {
                            f.dir *= -1.0;
                        }
                        f.pos.y = f.base_y;
                    }
                }
                FoodKind::Goanna => {
                    f.pos.x += f.dir * 24.0 * dt;
                    if (f.pos.x - f.base_x).abs() > 48.0 {
                        f.dir *= -1.0;
                    }
                }
                FoodKind::Roadkill => {}
            }
            if aabb_overlap(ppos, phalf, f.pos, Vec2::new(f.half.x + 6.0, f.half.y + 6.0)) {
                f.alive = false;
                gained.push((f.kind, f.pos));
            }
        }
        for (kind, pos) in gained {
            let (z, hp, pts, col) = kind.rewards();
            self.player.zoomies = (self.player.zoomies + z).min(MAX_ZOOMIES);
            self.player.hp = (self.player.hp + hp).min(MAX_HP);
            self.add_score(pts);
            self.food_eaten += 1;
            self.mixer.play_sfx(SND_SFX_EAT, true, 0.72);
            self.spawn_burst(pos, (col.r, col.g, col.b), 10, 170.0, 5.0);
        }
    }

    fn update_enemies(&mut self, dt: f32, walls: &[(Vec2, Vec2)]) {
        if self.alert_timer > 0.0 {
            self.alert_timer = (self.alert_timer - dt).max(0.0);
            if self.alert_timer <= 0.0 {
                self.alert_side = 0.0;
            }
        }
        let ppos = self.player.pos;
        let phalf = self.player.half;
        let dashing = self.player.is_dashing();
        let biting = self.player.is_biting();
        let (bite_pos, bite_half) = self.player.bite_hitbox();
        let facing = self.player.facing;
        let p_vy = self.player.vel.y;
        let t = self.time;

        let mut hit_player: Option<(i32, Vec2)> = None;
        let mut bounce_player = false;
        let mut zoomies_bonus = 0.0f32;
        let mut sfx_queue: Vec<(usize, bool, f32)> = Vec::new();
        let mut spawned_proj: Vec<Projectile> = Vec::new();
        let mut hit_bursts: Vec<(Vec2, (u8, u8, u8), u32)> = Vec::new();

        for en in &mut self.level.enemies {
            if !en.alive {
                continue;
            }
            en.hit_flash = (en.hit_flash - dt).max(0.0);
            en.hurt_invuln = (en.hurt_invuln - dt).max(0.0);
            en.turn_lock = (en.turn_lock - dt).max(0.0);
            en.anim_phase += dt * 7.5;
            en.squash = Vec2::new(1.0, 1.0);
            let dx = ppos.x - en.pos.x;
            let dist = dx.abs();
            en.timer -= dt;

            match en.kind {
                EnemyKind::Kangaroo => {
                    // Parabolic hop cycle: ONLY choose/flip direction while grounded so Kangaroo NEVER flips mid-hop!
                    let chasing = dist < 380.0;
                    let hop_rate = if chasing { 1.15 } else { 0.85 };
                    en.hop_phase = (en.hop_phase + dt * hop_rate) % 1.0;

                    if en.hop_phase < 0.22 {
                        if en.turn_lock <= 0.0 {
                            if chasing && dx.abs() > 42.0 {
                                en.dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                            } else if (en.pos.x - en.origin.x).abs() > 160.0 {
                                en.dir = if en.pos.x > en.origin.x { -1.0 } else { 1.0 };
                                en.turn_lock = 0.35;
                            }
                        }
                        en.vel_x += (0.0 - en.vel_x) * (dt * 12.0).min(1.0);
                        en.pos.y = LEVEL_FLOOR_Y + 48.0;
                        en.squash = Vec2::new(1.12, 0.88);
                    } else {
                        let u = (en.hop_phase - 0.22) / 0.78;
                        let arc = 4.0 * u * (1.0 - u);
                        let hop_h = if chasing { 92.0 } else { 48.0 };
                        let target_vx = en.dir * (if chasing { en.speed } else { 85.0 });
                        en.vel_x += (target_vx - en.vel_x) * (dt * 10.0).min(1.0);
                        en.pos.y = LEVEL_FLOOR_Y + 48.0 + arc * hop_h;
                        en.squash = Vec2::new(0.92, 1.09);
                    }
                    en.pos.x += en.vel_x * dt;
                }
                EnemyKind::Emu => {
                    if en.turn_lock <= 0.0 && (en.pos.x - en.origin.x).abs() > 260.0 {
                        en.dir = if en.pos.x > en.origin.x { -1.0 } else { 1.0 };
                        en.turn_lock = 0.45;
                    }
                    let target_vx = en.dir * en.speed;
                    en.vel_x += (target_vx - en.vel_x) * (dt * 9.0).min(1.0);
                    en.pos.x += en.vel_x * dt;
                    en.pos.y = LEVEL_FLOOR_Y + 46.0 + (en.anim_phase * 2.0).sin().abs() * 6.0;
                    let bob = (en.anim_phase * 2.0).sin() * 0.04;
                    en.squash = Vec2::new(1.0 + bob, 1.0 - bob);
                }
                EnemyKind::Cassowary => {
                    let target_vx = if dist < 420.0 && (ppos.y - en.pos.y).abs() < 120.0 {
                        if en.state == 0 {
                            en.state = 1;
                            if en.turn_lock <= 0.0 && dx.abs() > 42.0 {
                                en.dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                            }
                            en.timer = 0.35;
                            0.0
                        } else if en.timer <= 0.0 {
                            en.dir * en.speed
                        } else {
                            en.squash = Vec2::new(1.10, 0.90);
                            0.0
                        }
                    } else {
                        en.state = 0;
                        if en.turn_lock <= 0.0 && (en.pos.x - en.origin.x).abs() > 150.0 {
                            en.dir = if en.pos.x > en.origin.x { -1.0 } else { 1.0 };
                            en.turn_lock = 0.45;
                        }
                        en.dir * 82.0
                    };
                    en.vel_x += (target_vx - en.vel_x) * (dt * 8.5).min(1.0);
                    en.pos.x += en.vel_x * dt;
                    en.pos.y = LEVEL_FLOOR_Y + 48.0 + (en.anim_phase * 1.8).sin().abs() * 5.0;
                }
                EnemyKind::TreeSnake => {
                    if en.state == 0 && dist < 130.0 {
                        en.state = 1;
                        en.timer = 0.25;
                    } else if en.state == 1 && en.timer <= 0.0 {
                        en.pos.y -= en.speed * dt;
                        if en.pos.y <= LEVEL_FLOOR_Y + 26.0 {
                            en.pos.y = LEVEL_FLOOR_Y + 26.0;
                            en.state = 2;
                            en.timer = 1.4;
                        }
                    } else if en.state == 2 && en.timer <= 0.0 {
                        en.pos.y += 120.0 * dt;
                        if en.pos.y >= en.origin.y {
                            en.pos.y = en.origin.y;
                            en.state = 0;
                        }
                    }
                    en.pos.x = en.origin.x + (en.anim_phase * 0.6).sin() * 6.0;
                }
                EnemyKind::Farmer => {
                    if en.turn_lock <= 0.0 && dx.abs() > 42.0 {
                        en.dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                    }
                    if dist < 460.0 && en.timer <= 0.0 {
                        en.timer = 2.1;
                        sfx_queue.push((SND_SFX_HORN, true, 0.52));
                        spawned_proj.push(Projectile {
                            pos: Vec2::new(en.pos.x + en.dir * 32.0, en.pos.y + 12.0),
                            vel: Vec2::new(en.dir * 420.0, 0.0),
                            half: Vec2::new(8.0, 4.0),
                            life: 1.4,
                            damage: 1,
                            soft_glow: false,
                            from_player: false,
                            color: (255, 224, 87),
                        });
                    }
                    en.squash = Vec2::new(1.0, 1.0 + (en.anim_phase * 0.45).sin() * 0.03);
                }
                EnemyKind::Kelpie => {
                    let target_vx = if dist < 380.0 {
                        if en.turn_lock <= 0.0 && dx.abs() > 42.0 {
                            en.dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                        }
                        en.dir * en.speed
                    } else {
                        0.0
                    };
                    en.vel_x += (target_vx - en.vel_x) * (dt * 9.5).min(1.0);
                    en.pos.x += en.vel_x * dt;
                    en.pos.y = LEVEL_FLOOR_Y + 28.0 + if en.vel_x.abs() > 25.0 { (en.anim_phase * 2.1).sin().abs() * 5.0 } else { 0.0 };
                }
                EnemyKind::Shark => {
                    if en.turn_lock <= 0.0 && (en.pos.x - en.origin.x).abs() > 240.0 {
                        en.dir = if en.pos.x > en.origin.x { -1.0 } else { 1.0 };
                        en.turn_lock = 0.45;
                    }
                    let target_vx = en.dir * en.speed;
                    en.vel_x += (target_vx - en.vel_x) * (dt * 6.0).min(1.0);
                    en.pos.x += en.vel_x * dt;
                    let wave = (en.anim_phase * 0.42).sin();
                    en.pos.y = LEVEL_FLOOR_Y + 58.0 + wave * 68.0;
                    en.squash = Vec2::new(1.04, 0.96);
                }
                EnemyKind::Crocodile => {
                    let target_vx = if dist < 360.0 && (ppos.y - en.pos.y).abs() < 110.0 {
                        if en.state == 0 {
                            en.state = 1;
                            if en.turn_lock <= 0.0 && dx.abs() > 42.0 {
                                en.dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                            }
                            en.timer = 0.32;
                            0.0
                        } else if en.timer <= 0.0 {
                            en.dir * en.speed
                        } else {
                            en.squash = Vec2::new(1.08, 0.92);
                            0.0
                        }
                    } else {
                        en.state = 0;
                        if en.turn_lock <= 0.0 && (en.pos.x - en.origin.x).abs() > 170.0 {
                            en.dir = if en.pos.x > en.origin.x { -1.0 } else { 1.0 };
                            en.turn_lock = 0.45;
                        }
                        en.dir * 95.0
                    };
                    en.vel_x += (target_vx - en.vel_x) * (dt * 8.0).min(1.0);
                    en.pos.x += en.vel_x * dt;
                    en.pos.y = LEVEL_FLOOR_Y + 24.0 + (en.anim_phase * 1.4).sin().abs() * 2.5;
                }
                EnemyKind::Bulldog => {
                    let target_vx = if dist < 360.0 {
                        if en.turn_lock <= 0.0 && dx.abs() > 42.0 {
                            en.dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                        }
                        en.dir * en.speed
                    } else {
                        if en.turn_lock <= 0.0 && (en.pos.x - en.origin.x).abs() > 160.0 {
                            en.dir = if en.pos.x > en.origin.x { -1.0 } else { 1.0 };
                            en.turn_lock = 0.45;
                        }
                        en.dir * 90.0
                    };
                    en.vel_x += (target_vx - en.vel_x) * (dt * 9.5).min(1.0);
                    en.pos.x += en.vel_x * dt;
                    en.pos.y = LEVEL_FLOOR_Y + 30.0 + (en.anim_phase * 2.0).sin().abs() * 4.5;
                }
                EnemyKind::Eagle => {
                    if en.state == 0 {
                        let tx = en.origin.x + (t * 1.4).sin() * 140.0;
                        let ty = en.origin.y + (t * 2.2).cos() * 20.0;
                        en.vel_x = (tx - en.pos.x) * 4.0;
                        en.dir = if en.vel_x >= 0.0 { 1.0 } else { -1.0 };
                        en.pos.x += en.vel_x * dt;
                        en.pos.y += (ty - en.pos.y) * (dt * 5.0).min(1.0);
                        if dist < 240.0 && ppos.y < en.pos.y {
                            en.state = 1;
                            en.dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                        }
                    } else {
                        en.pos.x += en.dir * en.speed * 0.85 * dt;
                        en.pos.y -= en.speed * 0.72 * dt;
                        if en.pos.y <= LEVEL_FLOOR_Y + 38.0 {
                            en.state = 0;
                        }
                    }
                }
                EnemyKind::Ute | EnemyKind::CityCar | EnemyKind::FreightTrain => {
                    if dist < 760.0 && !en.horn_played {
                        en.horn_played = true;
                        let is_train = en.kind == EnemyKind::FreightTrain;
                        sfx_queue.push((if is_train { SND_SFX_TRAIN } else { SND_SFX_HORN }, false, 0.72));
                        self.alert_text = match en.kind {
                            EnemyKind::FreightTrain => "INCOMING FREIGHT TRAIN!",
                            EnemyKind::CityCar => "INCOMING SYDNEY CAR!",
                            _ => "INCOMING ROAD UTE!",
                        };
                        self.alert_side = if dx < 0.0 { 1.0 } else { -1.0 };
                        self.alert_timer = 1.8;
                        self.shake_trauma = (self.shake_trauma + if is_train { 0.35 } else { 0.16 }).clamp(0.0, 1.0);
                    }
                    if dist < 900.0 || en.horn_played {
                        en.pos.x += en.dir * en.speed * dt;
                        en.pos.y = en.origin.y + (t * 24.0).sin() * 1.4;
                        if en.pos.x < en.origin.x - 1600.0 {
                            en.pos.x = en.origin.x + 600.0;
                            en.horn_played = false;
                        }
                    }
                }
                EnemyKind::RoadTrain | EnemyKind::DeliveryTruck => {
                    en.pos.y = en.origin.y + (t * 16.0).sin() * 1.0;
                }
            }

            if matches!(
                en.kind,
                EnemyKind::Kangaroo | EnemyKind::Emu | EnemyKind::Cassowary | EnemyKind::Kelpie | EnemyKind::Crocodile | EnemyKind::Bulldog
            ) && resolve_enemy_wall_bounce(&mut en.pos, &mut en.dir, en.half, walls)
            {
                en.vel_x = en.dir * en.vel_x.abs() * 0.5;
                en.turn_lock = 0.45;
            }

            let is_vehicle = matches!(
                en.kind,
                EnemyKind::Ute | EnemyKind::RoadTrain | EnemyKind::FreightTrain | EnemyKind::CityCar | EnemyKind::DeliveryTruck
            );

            // Attack 1: Bite Slash melee check (0 Zoomies cost)
            if biting && !is_vehicle && en.hurt_invuln <= 0.0 && aabb_overlap(bite_pos, bite_half, en.pos, en.half) {
                en.hp -= 1;
                en.hit_flash = 0.14;
                en.hurt_invuln = 0.22;
                en.pos.x += facing * 26.0;
                self.hit_stop = 0.03;
                self.shake_trauma = (self.shake_trauma + 0.18).clamp(0.0, 1.0);
                sfx_queue.push((SND_SFX_HIT, true, 0.72));
                hit_bursts.push((en.pos, (255, 214, 96), 12));
                if en.hp <= 0 {
                    en.alive = false;
                    let pts = if en.kind == EnemyKind::Cassowary { 250 } else { 200 };
                    self.score = self.score.saturating_add(pts);
                    if self.score > self.high_score {
                        self.high_score = self.score;
                    }
                    zoomies_bonus += 12.0;
                }
                continue;
            }

            if !aabb_overlap(ppos, phalf, en.pos, en.half) {
                continue;
            }
            if matches!(en.kind, EnemyKind::RoadTrain | EnemyKind::DeliveryTruck) && ppos.y > en.pos.y + en.half.y * 0.55 {
                continue;
            }

            // Bonus: Air Pounce Stomp (generous top-half check while descending)
            if !is_vehicle && !dashing && p_vy < -40.0 && ppos.y > en.pos.y {
                bounce_player = true;
                if en.hurt_invuln <= 0.0 {
                    en.hp -= 1;
                    en.hit_flash = 0.14;
                    en.hurt_invuln = 0.22;
                    self.hit_stop = 0.03;
                    self.shake_trauma = (self.shake_trauma + 0.16).clamp(0.0, 1.0);
                    sfx_queue.push((SND_SFX_HIT, true, 0.72));
                    hit_bursts.push((en.pos, (255, 224, 112), 12));
                    if en.hp <= 0 {
                        en.alive = false;
                        let pts = if en.kind == EnemyKind::Cassowary { 250 } else { 200 };
                        self.score = self.score.saturating_add(pts);
                        if self.score > self.high_score {
                            self.high_score = self.score;
                        }
                        zoomies_bonus += 12.0;
                    }
                }
            } else if dashing && !is_vehicle {
                if en.hurt_invuln <= 0.0 {
                    en.hp -= 2;
                    en.hit_flash = 0.14;
                    en.hurt_invuln = 0.22;
                    en.pos.x += facing * 30.0;
                    self.hit_stop = 0.04;
                    self.shake_trauma = (self.shake_trauma + 0.24).clamp(0.0, 1.0);
                    sfx_queue.push((SND_SFX_HIT, true, 0.72));
                    hit_bursts.push((en.pos, (255, 184, 72), 14));
                    if en.hp <= 0 {
                        en.alive = false;
                        let pts = if en.kind == EnemyKind::Cassowary { 250 } else { 200 };
                        self.score = self.score.saturating_add(pts);
                        if self.score > self.high_score {
                            self.high_score = self.score;
                        }
                        zoomies_bonus += 12.0;
                    }
                }
            } else {
                let kb = Vec2::new(if ppos.x < en.pos.x { -260.0 } else { 260.0 }, 310.0);
                let dmg = if en.kind == EnemyKind::FreightTrain { 5 } else { 1 };
                hit_player = Some((dmg, kb));
            }
        }

        if bounce_player {
            self.player.vel.y = JUMP_SPEED * 0.72;
            self.player.invuln_timer = self.player.invuln_timer.max(0.22);
            self.player.squash = Vec2::new(1.25, 0.78);
        }
        if zoomies_bonus > 0.0 {
            self.player.zoomies = (self.player.zoomies + zoomies_bonus).min(MAX_ZOOMIES);
        }
        for (sid, jit, gain) in sfx_queue {
            self.mixer.play_sfx(sid, jit, gain);
        }
        for p in spawned_proj {
            self.projectiles.push(p);
        }
        for (bp, col, cnt) in hit_bursts {
            self.spawn_burst(bp, col, cnt, 250.0, 5.5);
        }
        if let Some((dmg, kb)) = hit_player {
            self.damage_player(dmg, kb);
        }
    }

    fn update_projectiles(&mut self, dt: f32, walls: &[(Vec2, Vec2)]) {
        let ppos = self.player.pos;
        let phalf = self.player.half;
        let mut hit_player = None;
        let mut sfx_queue: Vec<(usize, bool, f32)> = Vec::new();
        let mut bursts: Vec<(Vec2, (u8, u8, u8), u32)> = Vec::new();
        let mut score_add = 0u64;
        let mut zoomies_add = 0.0f32;
        let mut boss_defeated = false;

        let mut enemies = std::mem::take(&mut self.level.enemies);
        let mut boss_opt = self.boss;

        self.projectiles.retain_mut(|proj| {
            proj.life -= dt;
            proj.pos.x += proj.vel.x * dt;
            proj.pos.y += proj.vel.y * dt;
            if proj.life <= 0.0 {
                return false;
            }
            for &(wp, wh) in walls {
                if aabb_overlap(proj.pos, proj.half, wp, wh) {
                    return false;
                }
            }
            if proj.from_player {
                let pdir = if proj.vel.x >= 0.0 { 1.0 } else { -1.0 };
                for en in &mut enemies {
                    if !en.alive {
                        continue;
                    }
                    let is_vehicle = matches!(
                        en.kind,
                        EnemyKind::Ute | EnemyKind::RoadTrain | EnemyKind::FreightTrain | EnemyKind::CityCar | EnemyKind::DeliveryTruck
                    );
                    if !is_vehicle && en.hurt_invuln <= 0.0 && aabb_overlap(proj.pos, proj.half, en.pos, en.half) {
                        en.hp -= proj.damage;
                        en.hit_flash = 0.14;
                        en.hurt_invuln = 0.22;
                        en.pos.x += pdir * 22.0;
                        sfx_queue.push((SND_SFX_HIT, true, 0.72));
                        bursts.push((en.pos, (255, 226, 108), 12));
                        if en.hp <= 0 {
                            en.alive = false;
                            score_add += if en.kind == EnemyKind::Cassowary { 250 } else { 200 };
                            zoomies_add += 12.0;
                        }
                        return false;
                    }
                }
                if let Some(boss) = boss_opt.as_mut() {
                    if boss.vulnerable && boss.hurt_invuln <= 0.0 && aabb_overlap(proj.pos, proj.half, boss.pos, boss.half) {
                        boss.hp -= proj.damage;
                        boss.hit_flash = 0.14;
                        boss.hurt_invuln = 0.24;
                        sfx_queue.push((SND_SFX_HIT, true, 0.76));
                        bursts.push((proj.pos, (255, 226, 108), 14));
                        if boss.hp <= 0 {
                            boss_defeated = true;
                        }
                        return false;
                    }
                }
                true
            } else {
                if aabb_overlap(proj.pos, proj.half, ppos, phalf) {
                    hit_player = Some((proj.damage, Vec2::new(proj.vel.x.signum() * 200.0, 220.0)));
                    return false;
                }
                true
            }
        });

        self.level.enemies = enemies;
        self.boss = boss_opt;
        if score_add > 0 {
            self.add_score(score_add);
        }
        if zoomies_add > 0.0 {
            self.player.zoomies = (self.player.zoomies + zoomies_add).min(MAX_ZOOMIES);
        }
        for (sid, jit, gain) in sfx_queue {
            self.mixer.play_sfx(sid, jit, gain);
        }
        for (bp, col, cnt) in bursts {
            self.spawn_burst(bp, col, cnt, 240.0, 5.5);
        }
        if boss_defeated {
            self.boss = None;
            self.add_score(2500);
            self.bosses_defeated += 1;
            self.mixer.play_sfx(SND_SFX_VICTORY, false, 0.8);
            if let Some(next_b) = self.biome.next() {
                self.start_biome(next_b, false);
            } else {
                self.state = GameState::Victory;
            }
            return;
        }
        if let Some((dmg, kb)) = hit_player {
            self.damage_player(dmg, kb);
        }
    }

    fn update_boss(&mut self, dt: f32) {
        let Some(mut boss) = self.boss else { return };
        let ppos = self.player.pos;
        let phalf = self.player.half;
        let dashing = self.player.is_dashing();
        let biting = self.player.is_biting();
        let (bite_pos, bite_half) = self.player.bite_hitbox();
        let mut boss_defeated = false;
        let mut hit_player = None;
        let mut spawned_proj = Vec::new();
        let mut bursts = Vec::new();
        let mut sfx_queue = Vec::new();

        let min_x = ARENA_LEFT_X + 110.0;
        let max_x = ARENA_RIGHT_X - 110.0;
        boss.hit_flash = (boss.hit_flash - dt).max(0.0);
        boss.hurt_invuln = (boss.hurt_invuln - dt).max(0.0);
        boss.phase_timer -= dt;
        boss.anim_phase += dt * 7.5;
        boss.squash = Vec2::new(1.0, 1.0);

        match boss.biome {
            BiomeId::CoastalForest => {
                if boss.phase_timer <= 0.0 {
                    boss.attack_idx = (boss.attack_idx + 1) % 2;
                    boss.dir = choose_boss_dir(boss.pos.x, ppos.x, boss.dir, min_x, max_x);
                    boss.phase_timer = if boss.attack_idx == 0 { 1.7 } else { 1.5 };
                    if boss.attack_idx == 1 {
                        sfx_queue.push((SND_SFX_BOSS_SLAM, false, 0.8));
                        self.add_shake(0.45);
                        for sdir in [-1.0, 1.0] {
                            spawned_proj.push(Projectile {
                                pos: Vec2::new(boss.pos.x, LEVEL_FLOOR_Y + 22.0),
                                vel: Vec2::new(sdir * 320.0, 0.0),
                                half: Vec2::new(16.0, 18.0),
                                life: 1.9,
                                damage: 1,
                                soft_glow: true,
                                from_player: false,
                                color: (255, 184, 62),
                            });
                        }
                    }
                }
                if boss.attack_idx == 0 {
                    let target_vx = boss.dir * 210.0;
                    boss.vel_x += (target_vx - boss.vel_x) * (dt * 9.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    boss.pos.y = LEVEL_FLOOR_Y + 78.0 + (self.time * 7.0).sin().abs() * 74.0;
                } else {
                    boss.vel_x += (0.0 - boss.vel_x) * (dt * 10.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    boss.pos.y = LEVEL_FLOOR_Y + 78.0;
                }
                boss.vulnerable = true;
            }
            BiomeId::Rainforest => {
                if boss.vulnerable {
                    boss.vel_x += (0.0 - boss.vel_x) * (dt * 10.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    boss.pos.y = LEVEL_FLOOR_Y + 82.0;
                    boss.squash = Vec2::new(1.05, 0.94);
                    if boss.phase_timer <= 0.0 {
                        boss.vulnerable = false;
                        boss.dir = choose_boss_dir(boss.pos.x, ppos.x, boss.dir, min_x, max_x);
                        boss.phase_timer = 2.0;
                    }
                } else {
                    if boss.phase_timer <= 0.0 {
                        boss.dir = choose_boss_dir(boss.pos.x, ppos.x, boss.dir, min_x, max_x);
                        boss.phase_timer = 2.0;
                    }
                    let target_vx = boss.dir * 340.0;
                    boss.vel_x += (target_vx - boss.vel_x) * (dt * 9.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    boss.pos.y = LEVEL_FLOOR_Y + 82.0 + (boss.anim_phase * 2.2).sin().abs() * 10.0;
                    let s = (boss.anim_phase * 2.2).sin() * 0.04;
                    boss.squash = Vec2::new(1.0 + s, 1.0 - s);
                    let mut log_hit = false;
                    for log in &mut self.level.logs {
                        if log.intact && aabb_overlap(boss.pos, boss.half, log.pos, log.half) {
                            log.intact = false;
                            boss.vulnerable = true;
                            boss.phase_timer = 3.2;
                            boss.vel_x = 0.0;
                            log_hit = true;
                            sfx_queue.push((SND_SFX_BOSS_SLAM, false, 0.8));
                            bursts.push((log.pos, (118, 72, 36), 22u32, 280.0, 8.0));
                            break;
                        }
                    }
                    if log_hit {
                        self.add_shake(0.5);
                    }
                }
            }
            BiomeId::TropicalBeach => {
                if boss.phase_timer <= 0.0 {
                    boss.attack_idx = (boss.attack_idx + 1) % 2;
                    boss.vulnerable = boss.attack_idx == 1;
                    boss.dir = choose_boss_dir(boss.pos.x, ppos.x, boss.dir, min_x, max_x);
                    boss.phase_timer = if boss.vulnerable { 3.0 } else { 2.0 };
                    if !boss.vulnerable {
                        sfx_queue.push((SND_SFX_BOSS_SLAM, false, 0.8));
                        self.add_shake(0.38);
                        for sdir in [-1.0, 1.0] {
                            spawned_proj.push(Projectile {
                                pos: Vec2::new(boss.pos.x, LEVEL_FLOOR_Y + 24.0),
                                vel: Vec2::new(sdir * 330.0, 0.0),
                                half: Vec2::new(16.0, 18.0),
                                life: 1.8,
                                damage: 1,
                                soft_glow: true,
                                from_player: false,
                                color: (115, 224, 255),
                            });
                        }
                    }
                }
                if !boss.vulnerable {
                    let target_vx = boss.dir * 290.0;
                    boss.vel_x += (target_vx - boss.vel_x) * (dt * 9.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    boss.pos.y = LEVEL_FLOOR_Y + 34.0 + (self.time * 9.0).sin().abs() * 8.0;
                } else {
                    boss.vel_x += (0.0 - boss.vel_x) * (dt * 10.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    boss.pos.y = LEVEL_FLOOR_Y + 34.0;
                }
            }
            BiomeId::SemiAridBush => {
                if boss.phase_timer <= 0.0 {
                    boss.attack_idx = (boss.attack_idx + 1) % 2;
                    boss.vulnerable = boss.attack_idx == 1;
                    boss.dir = choose_boss_dir(boss.pos.x, ppos.x, boss.dir, min_x, max_x);
                    boss.phase_timer = if boss.vulnerable { 3.0 } else { 2.2 };
                    if !boss.vulnerable {
                        sfx_queue.push((SND_SFX_HORN, false, 0.72));
                    }
                }
                if !boss.vulnerable {
                    let target_vx = boss.dir * 270.0;
                    boss.vel_x += (target_vx - boss.vel_x) * (dt * 9.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                } else {
                    boss.vel_x += (0.0 - boss.vel_x) * (dt * 10.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    if ((self.time * 14.0) as u32) % 4 == 0 {
                        bursts.push((Vec2::new(boss.pos.x - 56.0, boss.pos.y + 28.0), (235, 235, 235), 2, 90.0, 7.0));
                    }
                }
            }
            BiomeId::DeepDesert => {
                let target_vx = boss.dir * 120.0;
                boss.vel_x += (target_vx - boss.vel_x) * (dt * 9.0).min(1.0);
                boss.pos.x += boss.vel_x * dt;
                if boss.phase_timer <= 0.0 {
                    boss.phase_timer = 1.9;
                    sfx_queue.push((SND_SFX_TRAIN, false, 0.72));
                    self.add_shake(0.4);
                    spawned_proj.push(Projectile {
                        pos: Vec2::new(boss.pos.x - 95.0, boss.pos.y + 12.0),
                        vel: Vec2::new(if ppos.x < boss.pos.x { -360.0 } else { 360.0 }, 0.0),
                        half: Vec2::new(16.0, 16.0),
                        life: 2.2,
                        damage: 1,
                        soft_glow: true,
                        from_player: false,
                        color: (255, 230, 142),
                    });
                }
                boss.vulnerable = true;
            }
            BiomeId::Sydney => {
                if boss.phase_timer <= 0.0 {
                    boss.attack_idx = (boss.attack_idx + 1) % 2;
                    boss.vulnerable = boss.attack_idx == 1;
                    boss.dir = choose_boss_dir(boss.pos.x, ppos.x, boss.dir, min_x, max_x);
                    boss.phase_timer = if boss.vulnerable { 3.2 } else { 2.1 };
                    if !boss.vulnerable {
                        sfx_queue.push((SND_SFX_HORN, false, 0.78));
                        self.add_shake(0.34);
                    } else {
                        spawned_proj.push(Projectile {
                            pos: Vec2::new(boss.pos.x + boss.dir * 120.0, LEVEL_FLOOR_Y + 26.0),
                            vel: Vec2::new(boss.dir * 340.0, 0.0),
                            half: Vec2::new(16.0, 16.0),
                            life: 2.0,
                            damage: 1,
                            soft_glow: true,
                            from_player: false,
                            color: (255, 184, 78),
                        });
                    }
                }
                if !boss.vulnerable {
                    let target_vx = boss.dir * 310.0;
                    boss.vel_x += (target_vx - boss.vel_x) * (dt * 9.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    boss.pos.y = LEVEL_FLOOR_Y + 51.0 + (self.time * 18.0).sin().abs() * 2.5;
                } else {
                    boss.vel_x += (0.0 - boss.vel_x) * (dt * 10.0).min(1.0);
                    boss.pos.x += boss.vel_x * dt;
                    if ((self.time * 14.0) as u32) % 4 == 0 {
                        bursts.push((Vec2::new(boss.pos.x + boss.dir * 72.0, boss.pos.y + 36.0), (242, 242, 250), 2, 100.0, 7.5));
                    }
                }
            }
        }

        let hit_wall = resolve_boss_arena_bounds(&mut boss.pos.x, &mut boss.dir, &mut boss.vel_x, min_x, max_x);
        // Prevent Rainforest boss softlock once all hollow logs have been shattered
        if hit_wall
            && boss.biome == BiomeId::Rainforest
            && !boss.vulnerable
            && !self.level.logs.iter().any(|l| l.intact)
        {
            boss.pos.x = (boss.pos.x + boss.dir * 12.0).clamp(min_x, max_x);
            boss.vulnerable = true;
            boss.phase_timer = 3.0;
            self.add_shake(0.45);
            sfx_queue.push((SND_SFX_BOSS_SLAM, false, 0.8));
            bursts.push((boss.pos, (220, 174, 92), 18u32, 250.0, 7.0));
        }

        let bite_hits = biting && boss.vulnerable && aabb_overlap(bite_pos, bite_half, boss.pos, boss.half);
        let body_overlap = aabb_overlap(ppos, phalf, boss.pos, boss.half);
        let stomp_hits = body_overlap
            && boss.vulnerable
            && !dashing
            && self.player.vel.y < -40.0
            && ppos.y > boss.pos.y;

        if bite_hits {
            self.player.invuln_timer = self.player.invuln_timer.max(0.24);
            if boss.hurt_invuln <= 0.0 {
                boss.hp -= 1;
                boss.hit_flash = 0.14;
                boss.hurt_invuln = 0.24;
                self.hit_stop = 0.03;
                self.add_shake(0.28);
                self.pending_rumble = Some((0.5, 0.4, 110));
                sfx_queue.push((SND_SFX_HIT, true, 0.76));
                bursts.push((bite_pos, (255, 224, 108), 14, 240.0, 6.0));
                if boss.hp <= 0 {
                    boss_defeated = true;
                }
            }
        } else if stomp_hits {
            self.player.vel.y = JUMP_SPEED * 0.72;
            self.player.invuln_timer = self.player.invuln_timer.max(0.26);
            self.player.squash = Vec2::new(1.25, 0.78);
            if boss.hurt_invuln <= 0.0 {
                boss.hp -= 1;
                boss.hit_flash = 0.14;
                boss.hurt_invuln = 0.24;
                self.hit_stop = 0.03;
                self.add_shake(0.24);
                sfx_queue.push((SND_SFX_HIT, true, 0.76));
                bursts.push((Vec2::new(ppos.x, boss.pos.y + boss.half.y * 0.6), (255, 224, 108), 14, 240.0, 6.0));
                if boss.hp <= 0 {
                    boss_defeated = true;
                }
            }
        } else if body_overlap {
            if dashing {
                if boss.vulnerable && boss.hurt_invuln <= 0.0 {
                    boss.hp -= 2;
                    boss.hit_flash = 0.14;
                    boss.hurt_invuln = 0.24;
                    self.hit_stop = 0.04;
                    self.add_shake(0.42);
                    self.pending_rumble = Some((0.8, 0.6, 160));
                    sfx_queue.push((SND_SFX_HIT, true, 0.78));
                    bursts.push((Vec2::new((ppos.x + boss.pos.x) * 0.5, (ppos.y + boss.pos.y) * 0.5), (255, 214, 72), 18, 280.0, 7.0));
                    if boss.hp <= 0 {
                        boss_defeated = true;
                    }
                }
            } else {
                hit_player = Some((1, Vec2::new(if ppos.x < boss.pos.x { -320.0 } else { 320.0 }, 340.0)));
            }
        }

        for (sid, jit, gain) in sfx_queue {
            self.mixer.play_sfx(sid, jit, gain);
        }
        for p in spawned_proj {
            self.projectiles.push(p);
        }
        for (bp, col, cnt, spd, sz) in bursts {
            self.spawn_burst(bp, col, cnt, spd, sz);
        }

        if boss_defeated {
            self.boss = None;
            self.add_score(2500);
            self.bosses_defeated += 1;
            self.mixer.play_sfx(SND_SFX_VICTORY, false, 0.8);
            if let Some(next_b) = self.biome.next() {
                self.start_biome(next_b, false);
            } else {
                self.state = GameState::Victory;
            }
            return;
        }

        self.boss = Some(boss);
        if let Some((dmg, kb)) = hit_player {
            self.damage_player(dmg, kb);
        }
    }

    fn update_particles(&mut self, dt: f32) {
        self.ambient_timer -= dt;
        if self.ambient_timer <= 0.0 && self.particles.len() < 160 {
            self.ambient_timer = 0.22;
            let col = self.biome.ambient_color();
            let px = self.cam_x + (self.rand_f32() - 0.5) * (VIEW_W as f32);
            let py = self.cam_y + (self.rand_f32() - 0.35) * (VIEW_H as f32);
            let vx = -28.0 - self.rand_f32() * 35.0;
            let vy = (self.rand_f32() - 0.5) * 26.0;
            let sz = 3.5 + self.rand_f32() * 2.5;
            self.particles.push(Particle {
                pos: Vec2::new(px, py),
                vel: Vec2::new(vx, vy),
                life: 1.6,
                max_life: 1.6,
                gravity: 0.0,
                size: sz,
                color: col,
            });
        }
        self.particles.retain_mut(|p| {
            p.life -= dt;
            p.vel.y -= p.gravity * dt;
            p.pos.x += p.vel.x * dt;
            p.pos.y += p.vel.y * dt;
            p.life > 0.0
        });
    }

    fn update_camera(&mut self, dt: f32) {
        let (target_x, target_y) = match self.state {
            GameState::BossFight => ((ARENA_LEFT_X + ARENA_RIGHT_X) * 0.5, 40.0),
            GameState::Playing => (
                (self.player.pos.x + self.player.facing * 95.0).clamp(240.0, 3920.0),
                (self.player.pos.y + 85.0).clamp(15.0, 120.0),
            ),
            _ => (320.0, 20.0),
        };
        let k = (dt * 6.5).min(1.0);
        self.cam_x += (target_x - self.cam_x) * k;
        self.cam_y += (target_y - self.cam_y) * k;
        if self.shake_trauma > 0.0 {
            self.shake_trauma = (self.shake_trauma - dt * 2.4).max(0.0);
        }
    }

    #[inline]
    fn world_to_screen(&self, wx: f32, wy: f32, cam_x: f32, cam_y: f32) -> (f32, f32) {
        (wx - cam_x + (VIEW_W as f32) * 0.5, (VIEW_H as f32) * 0.5 - (wy - cam_y))
    }

    pub fn render(&self, canvas: &mut Canvas) {
        if self.state == GameState::Menu {
            self.render_menu(canvas);
            return;
        }

        let shake = self.shake_trauma * self.shake_trauma;
        let ox = (self.time * 43.0).sin() * shake * 14.0;
        let oy = (self.time * 57.0).cos() * shake * 11.0;
        let cx = self.cam_x + ox;
        let cy = self.cam_y + oy;

        // 1. Seamless parallax panorama with heat-haze distortion
        blit_parallax_pano(canvas, self.biome.pano_img(), cx * 0.35, self.biome.heat_haze(), self.time);

        // 2. Boss arena beacon
        let (bx, by) = self.world_to_screen(BOSS_TRIGGER_X, LEVEL_FLOOR_Y + 80.0, cx, cy);
        draw_soft_glow(canvas, bx, by, 28.0, 96.0, 255, 198, 72, 0.52);

        // 3. Solid geometry & rails
        for s in &self.level.solids {
            let (tlx, tly) = self.world_to_screen(s.pos.x - s.size.x * 0.5, s.pos.y + s.size.y * 0.5, cx, cy);
            blit_tiled_block(canvas, s.img_id, tlx.round() as i32, tly.round() as i32, s.size.x.round() as i32, s.size.y.round() as i32, s.tile_x, s.tile_y);
        }
        if self.biome.has_rail() {
            let (tlx, tly) = self.world_to_screen(-300.0, LEVEL_FLOOR_Y + 16.0, cx, cy);
            blit_tiled_block(canvas, IMG_RAIL_TRACKS, tlx.round() as i32, tly.round() as i32, 4800, 24, true, false);
        }
        if self.arena_gate_active {
            let (tlx, tly) = self.world_to_screen(ARENA_LEFT_X - 39.0, LEVEL_FLOOR_Y + 640.0, cx, cy);
            blit_tiled_block(canvas, self.biome.climb_img(), tlx.round() as i32, tly.round() as i32, 42, 640, false, true);
        }

        // 4. Fences & hollow logs
        for f in &self.level.fences {
            if f.broken {
                continue;
            }
            let (sx, sy) = self.world_to_screen(f.pos.x, f.pos.y, cx, cy);
            blit_sprite(canvas, IMG_FENCE, sx, sy, 40.0, 72.0, false, [1.0, 1.0, 1.0], 1.0);
        }
        for log in &self.level.logs {
            if !log.intact {
                continue;
            }
            let (sx, sy) = self.world_to_screen(log.pos.x, log.pos.y, cx, cy);
            blit_sprite(canvas, IMG_HOLLOW_LOG, sx, sy, 112.0, 68.0, false, [1.0, 1.0, 1.0], 1.0);
        }

        // 5. Food items
        for f in &self.level.food {
            if !f.alive {
                continue;
            }
            let (sx, sy) = self.world_to_screen(f.pos.x, f.pos.y, cx, cy);
            let sz = f.kind.display_size();
            let scale = if self.scent_active { 1.0 + (self.time * 8.0).sin() * 0.14 } else { 1.0 };
            let tint = if self.scent_active { [1.45, 1.32, 0.92] } else { [1.0, 1.0, 1.0] };
            blit_sprite(canvas, f.kind.img_id(), sx, sy, sz.x * scale, sz.y * scale, f.dir < 0.0, tint, 1.0);
        }

        // 6. Enemies & light cones
        for en in &self.level.enemies {
            if !en.alive {
                continue;
            }
            let (sx, sy) = self.world_to_screen(en.pos.x, en.pos.y + 4.0, cx, cy);
            let img_id = match en.kind {
                EnemyKind::Kangaroo => IMG_ENEMY_KANGAROO,
                EnemyKind::Emu => IMG_ENEMY_EMU,
                EnemyKind::Cassowary => IMG_ENEMY_CASSOWARY,
                EnemyKind::TreeSnake => IMG_ENEMY_SNAKE,
                EnemyKind::Farmer => IMG_ENEMY_FARMER,
                EnemyKind::Kelpie => IMG_ENEMY_KELPIE,
                EnemyKind::Eagle => IMG_ENEMY_EAGLE,
                EnemyKind::Shark => IMG_ENEMY_SHARK,
                EnemyKind::Crocodile => IMG_ENEMY_CROCODILE,
                EnemyKind::Bulldog => IMG_ENEMY_BULLDOG,
                EnemyKind::CityCar => IMG_ENEMY_CAR,
                EnemyKind::DeliveryTruck => IMG_ENEMY_TRUCK,
                EnemyKind::Ute => IMG_ENEMY_UTE,
                EnemyKind::RoadTrain => IMG_ENEMY_ROADTRAIN,
                EnemyKind::FreightTrain => IMG_ENEMY_TRAIN,
            };
            let flip_x = if matches!(en.kind, EnemyKind::Ute | EnemyKind::RoadTrain | EnemyKind::FreightTrain | EnemyKind::CityCar | EnemyKind::DeliveryTruck) {
                en.dir > 0.0
            } else {
                en.dir < 0.0
            };
            match en.kind {
                EnemyKind::Farmer => draw_light_cone(canvas, sx + en.dir * 26.0, sy - 10.0, en.dir, 180.0, 48.0, 255, 240, 142, 0.24),
                EnemyKind::CityCar => draw_light_cone(canvas, sx + en.dir * 76.0, sy + 4.0, en.dir, 200.0, 46.0, 255, 245, 184, 0.34),
                EnemyKind::DeliveryTruck => draw_light_cone(canvas, sx + en.dir * 96.0, sy + 10.0, en.dir, 210.0, 50.0, 255, 242, 168, 0.32),
                EnemyKind::Ute => draw_light_cone(canvas, sx + en.dir * 82.0, sy + 4.0, en.dir, 220.0, 52.0, 255, 245, 174, 0.36),
                EnemyKind::RoadTrain => draw_light_cone(canvas, sx + en.dir * 134.0, sy + 8.0, en.dir, 240.0, 58.0, 255, 242, 158, 0.32),
                EnemyKind::FreightTrain => draw_light_cone(canvas, sx + en.dir * 164.0, sy, en.dir, 290.0, 68.0, 255, 245, 184, 0.40),
                _ => {}
            }
            let en_tint = if en.hit_flash > 0.0 { [2.6, 2.6, 2.6] } else { [1.0, 1.0, 1.0] };
            blit_sprite(canvas, img_id, sx, sy, en.display_size.x * en.squash.x, en.display_size.y * en.squash.y, flip_x, en_tint, 1.0);
        }

        // 7. Boss
        if let Some(boss) = self.boss {
            let (sx, sy) = self.world_to_screen(boss.pos.x, boss.pos.y, cx, cy);
            let img_id = match boss.biome {
                BiomeId::CoastalForest => IMG_BOSS_ALPHA_ROO,
                BiomeId::Rainforest => IMG_BOSS_CASSOWARY,
                BiomeId::TropicalBeach => IMG_BOSS_KING_SALTIE,
                BiomeId::SemiAridBush => IMG_BOSS_STATION_UTE,
                BiomeId::DeepDesert => IMG_BOSS_GHAN,
                BiomeId::Sydney => IMG_BOSS_MEGA_TRUCK,
            };
            if matches!(boss.biome, BiomeId::SemiAridBush | BiomeId::DeepDesert | BiomeId::Sydney) {
                draw_light_cone(canvas, sx + boss.dir * 110.0, sy + 4.0, boss.dir, 250.0, 62.0, 255, 240, 150, 0.38);
            }
            let tint = if boss.hit_flash > 0.0 {
                [2.6, 2.6, 2.6]
            } else if boss.vulnerable && matches!(boss.biome, BiomeId::Rainforest | BiomeId::TropicalBeach | BiomeId::SemiAridBush | BiomeId::Sydney) {
                let p = 1.15 + (self.time * 10.0).sin() * 0.18;
                [p * 1.25, p * 0.95, 0.65]
            } else {
                [1.0, 1.0, 1.0]
            };
            blit_sprite(canvas, img_id, sx, sy, boss.display_size.x * boss.squash.x, boss.display_size.y * boss.squash.y, boss.dir > 0.0, tint, 1.0);
        }

        // 8. Player Dingo (with smooth running stride bob)
        let bob = if self.player.body.grounded && self.player.vel.x.abs() > 35.0 {
            (self.player.run_phase * 4.0).sin().abs() * 3.5
        } else {
            0.0
        };
        let (px, py) = self.world_to_screen(self.player.pos.x, self.player.pos.y + 4.0 + bob, cx, cy);
        if self.player.is_dashing() {
            draw_soft_glow(canvas, px, py, 60.0, 38.0, 255, 214, 62, 0.52);
        }
        let (dingo_img, bw, bh) = if self.player.is_dashing() {
            (IMG_DINGO_DASH, 98.0, 48.0)
        } else if !self.player.body.grounded {
            (IMG_DINGO_JUMP, 78.0, 62.0)
        } else if self.player.vel.x.abs() > 35.0 {
            if (self.player.run_phase as i32) % 2 == 0 {
                (IMG_DINGO_RUN1, 86.0, 52.0)
            } else {
                (IMG_DINGO_RUN2, 86.0, 52.0)
            }
        } else {
            (IMG_DINGO_IDLE, 76.0, 58.0)
        };
        let flicker = self.player.invuln_timer > 0.0 && ((self.time * 24.0) as u32) % 2 == 0 && !self.player.is_dashing();
        let tint = if self.player.hit_flash > 0.0 {
            [2.6, 2.6, 2.6]
        } else if self.player.is_dashing() {
            [1.18, 1.06, 0.78]
        } else {
            [1.0, 1.0, 1.0]
        };
        let alpha = if flicker { 0.35 } else { 1.0 };
        blit_sprite(
            canvas,
            dingo_img,
            px,
            py,
            bw * self.player.squash.x,
            bh * self.player.squash.y,
            self.player.facing < 0.0,
            tint,
            alpha,
        );

        // Bite Slash visual crescent arc in front of Dingo
        if self.player.is_biting() {
            let (bp, _) = self.player.bite_hitbox();
            let (bsx, bsy) = self.world_to_screen(bp.x, bp.y, cx, cy);
            let f = self.player.facing;
            draw_soft_glow(canvas, bsx, bsy, 34.0, 26.0, 255, 224, 110, 0.55);
            for i in -8i32..=8i32 {
                let t = i as f32 / 8.0;
                let arc_x = bsx + f * (18.0 - t * t * 14.0);
                let arc_y = bsy + t * 20.0;
                canvas.fill_rect(arc_x as i32 - 2, arc_y as i32 - 2, 5, 5, Color::rgb(255, 250, 210));
            }
        }

        // 9. Projectiles & Particles
        for proj in &self.projectiles {
            let (sx, sy) = self.world_to_screen(proj.pos.x, proj.pos.y, cx, cy);
            if proj.from_player {
                let f = if proj.vel.x >= 0.0 { 1.0 } else { -1.0 };
                draw_soft_glow(canvas, sx, sy, 26.0, 26.0, proj.color.0, proj.color.1, proj.color.2, 0.65);
                for ring in [0.0f32, -8.0f32] {
                    for i in -7i32..=7i32 {
                        let t = i as f32 / 7.0;
                        let ax = sx + f * (ring + 10.0 - t * t * 9.0);
                        let ay = sy + t * 18.0;
                        canvas.fill_rect(ax as i32 - 1, ay as i32 - 1, 3, 3, Color::rgb(255, 246, 178));
                    }
                }
            } else if proj.soft_glow {
                draw_soft_glow(canvas, sx, sy, 28.0, 22.0, proj.color.0, proj.color.1, proj.color.2, 0.9);
            } else {
                canvas.fill_rect(sx as i32 - 9, sy as i32 - 3, 18, 6, Color::rgb(proj.color.0, proj.color.1, proj.color.2));
            }
        }
        for p in &self.particles {
            let (sx, sy) = self.world_to_screen(p.pos.x, p.pos.y, cx, cy);
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
            draw_soft_glow(canvas, sx, sy, p.size * t + 2.0, p.size * t + 2.0, p.color.0, p.color.1, p.color.2, t * 0.78);
        }

        // 10. Scent Sense overlay
        if self.scent_blend > 0.02 {
            let a = (self.scent_blend * 115.0) as u8;
            canvas.fill_rect(0, 0, VIEW_W as i32, VIEW_H as i32, Color::rgba(14, 18, 38, a));
            let line_col = Color::rgba(255, 220, 96, (self.scent_blend * 210.0) as u8);
            for f in &self.level.food {
                if !f.alive {
                    continue;
                }
                let (fx, fy) = self.world_to_screen(f.pos.x, f.pos.y, cx, cy);
                draw_soft_glow(canvas, fx, fy, 42.0, 42.0, 255, 218, 86, self.scent_blend * 0.45);
                if (f.pos.x - self.player.pos.x).abs() < 680.0 {
                    draw_dashed_line(canvas, px, py, fx, fy, line_col);
                }
            }
            for log in &self.level.logs {
                if !log.intact {
                    continue;
                }
                let (lx, ly) = self.world_to_screen(log.pos.x, log.pos.y, cx, cy);
                draw_soft_glow(canvas, lx, ly, 56.0, 42.0, 110, 235, 130, self.scent_blend * 0.42);
            }
        }

        // 11. HUD / State overlays
        self.render_hud(canvas);
        match self.state {
            GameState::BiomeIntro => self.render_intro_overlay(canvas),
            GameState::GameOver => self.render_end_overlay(canvas, "GAME OVER", Color::rgb(255, 92, 68), "PRESS START / JUMP FOR MENU"),
            GameState::Victory => self.render_end_overlay(canvas, "ALL 6 BIOMES CLEARED!", Color::rgb(255, 214, 72), "ALL 6 BOSSES DEFEATED - PRESS START"),
            _ => {}
        }
    }

    fn render_menu(&self, canvas: &mut Canvas) {
        blit_fullscreen(canvas, IMG_TITLE_BG);

        // Top Title Header
        canvas.fill_rect(250, 22, 460, 74, Color::rgba(20, 10, 4, 135));
        canvas.draw_text_centered(VIEW_W as i32 / 2 + 3, 35, "DINGO DASH", Color::rgba(40, 14, 4, 230), 6);
        canvas.draw_text_centered(VIEW_W as i32 / 2, 32, "DINGO DASH", Color::rgb(255, 214, 72), 6);
        canvas.draw_text_centered(VIEW_W as i32 / 2, 82, "OUTBACK PRECISION PLATFORMER", Color::rgb(255, 242, 210), 2);

        // Non-selectable 6-stage campaign journey strip
        canvas.fill_rect(80, 404, 800, 32, Color::rgba(16, 14, 16, 180));
        canvas.stroke_rect(80, 404, 800, 32, Color::rgba(255, 210, 110, 120));
        canvas.draw_text_centered(
            VIEW_W as i32 / 2,
            416,
            "1.COASTAL > 2.RAINFOREST > 3.BEACH > 4.BUSH > 5.DESERT > 6.SYDNEY",
            Color::rgb(252, 236, 198),
            1,
        );

        // Pulsing PLAY pill
        let pulse = 0.85 + (self.time * 4.0).sin() * 0.14;
        let pg = (150.0 * pulse + 18.0).clamp(0.0, 255.0) as u8;
        canvas.fill_rect(250, 448, 460, 38, Color::rgba(240, pg, 30, 238));
        canvas.stroke_rect(250, 448, 460, 38, Color::rgb(255, 236, 150));
        canvas.draw_text_centered(VIEW_W as i32 / 2, 461, "PLAY CAMPAIGN - PRESS START", Color::rgb(36, 14, 4), 2);

        // Controls strip
        canvas.fill_rect(70, 496, 820, 26, Color::rgba(12, 12, 20, 178));
        canvas.draw_text_centered(
            VIEW_W as i32 / 2,
            505,
            "MOVE: ARROWS/STICK  JUMP: SPACE/A  BITE: X/B  DASH: C/X  BARK: V/Y  SCENT: Q/E/L1",
            Color::rgb(232, 236, 244),
            1,
        );
    }

    fn render_hud(&self, canvas: &mut Canvas) {
        // Top-left panel: HP + Zoomies + Attack Legend
        canvas.fill_rect(14, 12, 276, 74, Color::rgba(14, 14, 20, 172));
        canvas.stroke_rect(14, 12, 276, 74, Color::rgba(255, 214, 110, 110));
        let hp_label = format!("HP {}/{}", self.player.hp.max(0), MAX_HP);
        canvas.draw_text(24, 20, &hp_label, Color::rgb(255, 198, 122), 2);
        for i in 0..MAX_HP {
            let hx = 108 + i * 24;
            let c = if i < self.player.hp { Color::rgb(235, 62, 54) } else { Color::rgb(72, 44, 44) };
            canvas.fill_rect(hx, 20, 18, 14, c);
            canvas.stroke_rect(hx, 20, 18, 14, Color::rgb(255, 218, 180));
        }
        canvas.draw_text(24, 44, "ZOOM", Color::rgb(255, 224, 96), 1);
        let zfill = ((self.player.zoomies / MAX_ZOOMIES).clamp(0.0, 1.0) * 212.0) as i32;
        canvas.fill_rect(60, 42, 212, 14, Color::rgb(36, 30, 18));
        let zcol = if self.player.zoomies >= DASH_COST { Color::rgb(255, 206, 48) } else { Color::rgb(138, 112, 52) };
        canvas.fill_rect(60, 42, zfill, 14, zcol);
        canvas.stroke_rect(60, 42, 212, 14, Color::rgba(255, 232, 140, 150));
        canvas.draw_text(24, 65, "X:BITE  C:DASH  V:BARK  Q:SCENT", Color::rgb(220, 226, 238), 1);

        // Top-right panel: Stage + Biome + Score
        canvas.fill_rect(VIEW_W as i32 - 266, 12, 252, 54, Color::rgba(14, 14, 20, 172));
        canvas.stroke_rect(VIEW_W as i32 - 266, 12, 252, 54, Color::rgba(255, 214, 110, 110));
        let st_lbl = format!("STG {}/6  {}", self.biome.stage_number(), self.biome.short_title());
        canvas.draw_text_centered(VIEW_W as i32 - 140, 20, &st_lbl, Color::rgb(255, 220, 118), 2);
        let score_str = format!("SCORE {:06}", self.score);
        canvas.draw_text_centered(VIEW_W as i32 - 140, 43, &score_str, Color::WHITE, 2);

        // Incoming hazard alert
        if self.alert_timer > 0.0 && !self.alert_text.is_empty() {
            let blink = ((self.time * 12.0) as u32) % 2 == 0;
            let bg = if blink { Color::rgba(205, 42, 26, 225) } else { Color::rgba(140, 24, 16, 195) };
            canvas.fill_rect(280, 76, 400, 28, bg);
            canvas.draw_text_centered(VIEW_W as i32 / 2, 83, self.alert_text, Color::rgb(255, 240, 196), 2);
        }

        // Boss health bar
        if let Some(boss) = self.boss {
            let bw = 480i32;
            let bx = (VIEW_W as i32 - bw) / 2;
            let by = VIEW_H as i32 - 54;
            canvas.fill_rect(bx - 8, by - 22, bw + 16, 46, Color::rgba(14, 10, 12, 195));
            canvas.stroke_rect(bx - 8, by - 22, bw + 16, 46, Color::rgb(255, 190, 78));
            let status = if boss.vulnerable { "[VULNERABLE!]" } else { "[ARMORED]" };
            let label = format!("{}  {}/{}  {}", boss.biome.boss_name(), boss.hp.max(0), boss.max_hp, status);
            canvas.draw_text_centered(VIEW_W as i32 / 2, by - 16, &label, Color::rgb(255, 224, 122), 2);
            let fill = ((boss.hp.max(0) as f32 / boss.max_hp.max(1) as f32).clamp(0.0, 1.0) * bw as f32) as i32;
            let fill_col = if boss.vulnerable {
                Color::rgb(232, 58, 44)
            } else {
                Color::rgb(128, 138, 152)
            };
            canvas.fill_rect(bx, by + 2, bw, 14, Color::rgb(46, 20, 20));
            canvas.fill_rect(bx, by + 2, fill, 14, fill_col);
        }
    }

    fn render_intro_overlay(&self, canvas: &mut Canvas) {
        canvas.fill_rect(220, 200, 520, 120, Color::rgba(14, 10, 8, 205));
        canvas.stroke_rect(220, 200, 520, 120, Color::rgb(255, 214, 72));
        canvas.draw_text_centered(VIEW_W as i32 / 2, 226, self.biome.title(), Color::rgb(255, 218, 86), 4);
        canvas.draw_text_centered(VIEW_W as i32 / 2, 276, self.biome.subtitle(), Color::rgb(255, 240, 210), 2);
    }

    fn render_end_overlay(&self, canvas: &mut Canvas, title: &str, col: Color, prompt: &str) {
        canvas.fill_rect(0, 0, VIEW_W as i32, VIEW_H as i32, Color::rgba(10, 8, 14, 165));
        canvas.fill_rect(180, 170, 600, 190, Color::rgba(18, 14, 16, 230));
        canvas.stroke_rect(180, 170, 600, 190, col);
        canvas.draw_text_centered(VIEW_W as i32 / 2, 202, title, col, 4);
        let stats = format!("SCORE {}   FOOD {}   BOSSES {}/6", self.score, self.food_eaten, self.bosses_defeated);
        canvas.draw_text_centered(VIEW_W as i32 / 2, 260, &stats, Color::WHITE, 2);
        canvas.draw_text_centered(VIEW_W as i32 / 2, 306, prompt, Color::rgb(255, 226, 122), 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing_game_with_enemy(kind: EnemyKind, enemy_pos: Vec2) -> DingoGame {
        let mut g = DingoGame::new();
        g.state = GameState::Playing;
        g.player.pos = Vec2::new(300.0, LEVEL_FLOOR_Y + 22.0);
        g.player.facing = 1.0;
        g.player.zoomies = 0.0;
        g.player.body.grounded = true;
        g.level.enemies.clear();
        let mut e = build_biome(BiomeId::Rainforest).enemies[0];
        e.kind = kind;
        e.hp = if kind == EnemyKind::Cassowary { 3 } else { 1 };
        e.pos = enemy_pos;
        e.origin = enemy_pos;
        e.speed = 0.0;
        e.alive = true;
        g.level.enemies.push(e);
        g
    }

    #[test]
    fn bite_slash_kills_nearby_enemy_with_zero_zoomies() {
        let mut g = playing_game_with_enemy(EnemyKind::Emu, Vec2::new(348.0, LEVEL_FLOOR_Y + 22.0));
        let mut pcm = Vec::new();
        let inp = DingoInput { bite_pressed: true, ..Default::default() };
        g.step(1.0 / 60.0, inp, 44100, &mut pcm);
        assert!(!g.level.enemies[0].alive, "Bite Slash should kill a 1-HP Emu at zero Zoomies");
        assert!(g.score >= 200);
        assert!(g.player.zoomies >= 12.0);
    }

    #[test]
    fn sonic_bark_wave_kills_distant_enemy() {
        let mut g = playing_game_with_enemy(EnemyKind::Emu, Vec2::new(450.0, LEVEL_FLOOR_Y + 28.0));
        let mut pcm = Vec::new();
        g.step(1.0 / 60.0, DingoInput { bark_pressed: true, ..Default::default() }, 44100, &mut pcm);
        for _ in 0..35 {
            g.step(1.0 / 60.0, DingoInput::default(), 44100, &mut pcm);
            if !g.level.enemies[0].alive {
                break;
            }
        }
        assert!(!g.level.enemies[0].alive, "Sonic Bark Wave should hit and defeat a distant Emu");
    }

    #[test]
    fn air_pounce_stomp_bounces_and_damages_enemy() {
        let mut g = playing_game_with_enemy(EnemyKind::Emu, Vec2::new(300.0, LEVEL_FLOOR_Y + 22.0));
        g.player.pos = Vec2::new(300.0, LEVEL_FLOOR_Y + 62.0);
        g.player.vel.y = -240.0;
        g.player.body.grounded = false;
        let mut pcm = Vec::new();
        g.step(1.0 / 60.0, DingoInput::default(), 44100, &mut pcm);
        assert!(!g.level.enemies[0].alive, "Air pounce stomp should defeat 1-HP Emu");
        assert!(g.player.vel.y > 300.0, "Stomp should bounce Dingo upward");
    }

    #[test]
    fn cassowary_is_killable_by_attacks() {
        let mut g = playing_game_with_enemy(EnemyKind::Cassowary, Vec2::new(348.0, LEVEL_FLOOR_Y + 22.0));
        g.player.zoomies = 60.0;
        let mut pcm = Vec::new();
        g.step(1.0 / 60.0, DingoInput { dash_pressed: true, ..Default::default() }, 44100, &mut pcm);
        assert_eq!(g.level.enemies[0].hp, 1, "Zoomies Dash should deal 2 damage to Cassowary");
        g.level.enemies[0].hurt_invuln = 0.0;
        g.level.enemies[0].pos = Vec2::new(g.player.pos.x + 42.0, g.player.pos.y);
        g.player.dash_timer = 0.0;
        g.player.bite_cooldown = 0.0;
        g.hit_stop = 0.0;
        g.step(1.0 / 60.0, DingoInput { bite_pressed: true, ..Default::default() }, 44100, &mut pcm);
        assert!(!g.level.enemies[0].alive, "Follow-up Bite Slash should defeat Cassowary");
    }

    #[test]
    fn boss_bite_does_not_damage_player_during_hurt_invuln() {
        let mut g = DingoGame::new();
        g.state = GameState::BossFight;
        g.arena_gate_active = true;
        g.biome = BiomeId::CoastalForest;
        let mut boss = spawn_boss(BiomeId::CoastalForest);
        boss.pos = Vec2::new(ARENA_LEFT_X + 260.0, LEVEL_FLOOR_Y + 78.0);
        boss.vulnerable = true;
        boss.phase_timer = 10.0;
        boss.attack_idx = 1;
        g.boss = Some(boss);
        g.player.pos = Vec2::new(boss.pos.x - 52.0, boss.pos.y);
        g.player.facing = 1.0;
        g.player.hp = MAX_HP;
        g.player.body.grounded = true;
        let mut pcm = Vec::new();
        // Frame 1 bites boss; frames 2..8 remain overlapping while bite is active & boss hurt_invuln > 0
        g.step(1.0 / 60.0, DingoInput { bite_pressed: true, ..Default::default() }, 44100, &mut pcm);
        for _ in 0..8 {
            g.hit_stop = 0.0;
            g.step(1.0 / 60.0, DingoInput::default(), 44100, &mut pcm);
        }
        assert_eq!(g.player.hp, MAX_HP, "Biting a vulnerable boss must not deal contact damage to the player");
        assert!(g.boss.unwrap().hp < g.boss.unwrap().max_hp, "Boss HP bar should decrease on bite");
    }

    #[test]
    fn rainforest_boss_stuns_on_wall_when_logs_gone() {
        let mut g = DingoGame::new();
        g.start_biome(BiomeId::Rainforest, false);
        g.state = GameState::BossFight;
        g.arena_gate_active = true;
        for log in &mut g.level.logs {
            log.intact = false;
        }
        let mut boss = spawn_boss(BiomeId::Rainforest);
        boss.pos = Vec2::new(ARENA_LEFT_X + 111.0, LEVEL_FLOOR_Y + 82.0);
        boss.dir = -1.0;
        boss.vel_x = -340.0;
        boss.vulnerable = false;
        boss.phase_timer = 5.0;
        g.boss = Some(boss);
        g.player.pos = Vec2::new(ARENA_RIGHT_X - 200.0, LEVEL_FLOOR_Y + 22.0);
        let mut pcm = Vec::new();
        g.step(1.0 / 60.0, DingoInput::default(), 44100, &mut pcm);
        let stunned = g.boss.unwrap();
        assert!(stunned.vulnerable, "Matriarch Cassowary must become vulnerable on wall hit once logs are gone");
        assert_eq!(stunned.dir, 1.0, "Boss must turn inward away from the left wall");
        for _ in 0..10 {
            g.step(1.0 / 60.0, DingoInput::default(), 44100, &mut pcm);
            assert_eq!(g.boss.unwrap().dir, 1.0, "Boss must not strobe back toward the wall while stunned");
        }
    }

    #[test]
    fn rainforest_boss_spawn_does_not_overlap_hollow_logs() {
        let level = build_biome(BiomeId::Rainforest);
        let boss = spawn_boss(BiomeId::Rainforest);
        for log in &level.logs {
            assert!(
                !aabb_overlap(boss.pos, boss.half, log.pos, log.half),
                "Rainforest boss spawn overlapped hollow log at x={}",
                log.pos.x
            );
        }
    }

    #[test]
    fn menu_always_starts_campaign_at_coastal_forest() {
        assert!(!bank().sounds[SND_MUSIC_MENU].samples.is_empty(), "didgeridoo menu music must decode non-empty");
        let mut g = DingoGame::new();
        let mut pcm = Vec::new();
        g.step(1.0 / 60.0, DingoInput { start_pressed: true, ..Default::default() }, 44100, &mut pcm);
        assert_eq!(g.biome, BiomeId::CoastalForest);
        assert_eq!(g.state, GameState::BiomeIntro);
    }

    #[test]
    fn boss_wall_bounce_flips_once_and_never_strobes_while_stunned() {
        let min_x = ARENA_LEFT_X + 110.0;
        let max_x = ARENA_RIGHT_X - 110.0;

        let mut x = min_x - 5.0;
        let mut dir = -1.0;
        let mut vel_x = -200.0;
        assert!(resolve_boss_arena_bounds(&mut x, &mut dir, &mut vel_x, min_x, max_x));
        assert_eq!(x, min_x);
        assert_eq!(dir, 1.0);
        assert_eq!(vel_x, 0.0);
        assert!(!resolve_boss_arena_bounds(&mut x, &mut dir, &mut vel_x, min_x, max_x));
        assert_eq!(dir, 1.0);

        x = max_x + 4.0;
        dir = 1.0;
        vel_x = 240.0;
        assert!(resolve_boss_arena_bounds(&mut x, &mut dir, &mut vel_x, min_x, max_x));
        assert_eq!(x, max_x);
        assert_eq!(dir, -1.0);
        assert_eq!(vel_x, 0.0);
        assert!(!resolve_boss_arena_bounds(&mut x, &mut dir, &mut vel_x, min_x, max_x));
        assert_eq!(dir, -1.0);
    }

    #[test]
    fn kangaroo_does_not_flip_mid_hop() {
        let mut g = playing_game_with_enemy(EnemyKind::Kangaroo, Vec2::new(400.0, LEVEL_FLOOR_Y + 48.0));
        g.level.enemies[0].dir = 1.0;
        g.level.enemies[0].hop_phase = 0.35; // mid-air
        g.level.enemies[0].turn_lock = 0.0;
        g.player.pos = Vec2::new(200.0, LEVEL_FLOOR_Y + 22.0); // player is on the LEFT
        let mut pcm = Vec::new();
        for _ in 0..10 {
            g.step(1.0 / 60.0, DingoInput::default(), 44100, &mut pcm);
            assert_eq!(g.level.enemies[0].dir, 1.0, "Kangaroo must NOT flip direction mid-hop!");
        }
    }

    #[test]
    fn biome_campaign_advances_through_all_six_biomes() {
        let seq = [
            BiomeId::CoastalForest,
            BiomeId::Rainforest,
            BiomeId::TropicalBeach,
            BiomeId::SemiAridBush,
            BiomeId::DeepDesert,
            BiomeId::Sydney,
        ];
        assert_eq!(BiomeId::ALL, seq);
        for i in 0..seq.len() - 1 {
            assert_eq!(seq[i].next(), Some(seq[i + 1]));
        }
        assert_eq!(BiomeId::Sydney.next(), None);
    }

    #[test]
    fn tropical_beach_and_sydney_spawn_expected_content() {
        let beach = build_biome(BiomeId::TropicalBeach);
        assert!(beach.enemies.iter().any(|e| e.kind == EnemyKind::Shark));
        assert!(beach.enemies.iter().any(|e| e.kind == EnemyKind::Crocodile));
        assert_eq!(spawn_boss(BiomeId::TropicalBeach).biome, BiomeId::TropicalBeach);

        let sydney = build_biome(BiomeId::Sydney);
        assert!(sydney.enemies.iter().any(|e| e.kind == EnemyKind::Bulldog));
        assert!(sydney.enemies.iter().any(|e| e.kind == EnemyKind::CityCar));
        assert!(sydney.enemies.iter().any(|e| e.kind == EnemyKind::DeliveryTruck));
        assert_eq!(spawn_boss(BiomeId::Sydney).biome, BiomeId::Sydney);
    }
}
