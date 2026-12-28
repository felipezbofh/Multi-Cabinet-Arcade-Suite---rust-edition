//! Clean-room pure Rust implementation of Space Invaders (224x256).

use crate::common::{
    draw_rom_1bpp_16, draw_shadow_text, draw_shadow_text_centered, profile_start_hint, wants_start,
    Rng, ScoreTracker, SoftSynth, SynthWave,
};
use crate::rom_assets::invaders_assets::{
    INV_ALIEN_EXP, INV_BUNKER, INV_CANNON, INV_CRAB_0, INV_CRAB_1, INV_OCTOPUS_0, INV_OCTOPUS_1,
    INV_SQUID_0, INV_SQUID_1, INV_UFO,
};
use arcade_core::{ArcadeGame, Canvas, Color, ControllerProfileKind, GameContext, GameId};

const W: i32 = 224;
const BUNKER_W: usize = 22;
const BUNKER_H: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Attract,
    Playing,
    PlayerHit,
    WaveClear,
    GameOver,
}

#[derive(Clone, Debug)]
struct Alien {
    row: usize,
    col: usize,
    x: i32,
    y: i32,
    alive: bool,
}

#[derive(Clone, Debug)]
struct EnemyShot {
    x: f32,
    y: f32,
    kind: u8,
}

pub struct SpaceInvadersGame {
    rng: Rng,
    synth: SoftSynth,
    tracker: ScoreTracker,
    phase: Phase,
    timer: f32,
    score: u64,
    next_extra: u64,
    lives: i32,
    wave: u32,
    player_x: f32,
    shot_active: bool,
    shot_x: f32,
    shot_y: f32,
    shots_fired: usize,
    aliens: Vec<Alien>,
    alien_dir: i32,
    alien_anim: bool,
    march_timer: f32,
    march_note_idx: usize,
    enemy_shots: Vec<EnemyShot>,
    enemy_fire_timer: f32,
    bunkers: [[u8; BUNKER_W * BUNKER_H]; 4],
    ufo_active: bool,
    ufo_x: f32,
    ufo_dir: f32,
    ufo_timer: f32,
    ufo_snd_timer: f32,
    pop_timer: f32,
    pop_x: i32,
    pop_y: i32,
    pop_text: String,
    frame: u32,
}

impl SpaceInvadersGame {
    pub fn new() -> Self {
        let mut g = Self {
            rng: Rng::new(0x1978_59AC),
            synth: SoftSynth::new(),
            tracker: ScoreTracker::default(),
            phase: Phase::Attract,
            timer: 0.0,
            score: 0,
            next_extra: 1500,
            lives: 3,
            wave: 1,
            player_x: 105.0,
            shot_active: false,
            shot_x: 0.0,
            shot_y: 0.0,
            shots_fired: 0,
            aliens: Vec::new(),
            alien_dir: 1,
            alien_anim: false,
            march_timer: 0.0,
            march_note_idx: 0,
            enemy_shots: Vec::new(),
            enemy_fire_timer: 1.0,
            bunkers: [[0; BUNKER_W * BUNKER_H]; 4],
            ufo_active: false,
            ufo_x: 0.0,
            ufo_dir: 1.0,
            ufo_timer: 14.0,
            ufo_snd_timer: 0.0,
            pop_timer: 0.0,
            pop_x: 0,
            pop_y: 0,
            pop_text: String::new(),
            frame: 0,
        };
        g.reset();
        g
    }

    fn build_bunkers(&mut self) {
        for b in &mut self.bunkers {
            for y in 0..BUNKER_H {
                let row = INV_BUNKER[y];
                for x in 0..BUNKER_W {
                    b[y * BUNKER_W + x] = ((row >> (BUNKER_W - 1 - x)) & 1) as u8;
                }
            }
        }
    }

    fn spawn_wave(&mut self, wave: u32) {
        self.aliens.clear();
        let drop = ((wave.saturating_sub(1) % 6) as i32) * 8;
        for row in 0..5 {
            for col in 0..11 {
                self.aliens.push(Alien {
                    row,
                    col,
                    x: 26 + (col as i32) * 16,
                    y: 56 + drop + (row as i32) * 16,
                    alive: true,
                });
            }
        }
        self.alien_dir = 1;
        self.alien_anim = false;
        self.march_timer = 0.45;
        self.enemy_shots.clear();
        self.shot_active = false;
        self.ufo_active = false;
        self.ufo_timer = 13.0;
    }

    fn start_game(&mut self) {
        self.phase = Phase::Playing;
        self.score = 0;
        self.next_extra = 1500;
        self.lives = 3;
        self.wave = 1;
        self.shots_fired = 0;
        self.player_x = 105.0;
        self.build_bunkers();
        self.spawn_wave(1);
        self.synth.sfx_start();
    }

    fn add_score(&mut self, pts: u64) {
        self.score += pts;
        if self.score >= self.next_extra {
            self.lives += 1;
            self.next_extra = u64::MAX; // classic awards 1 extra cannon at 1500
            self.synth.sfx_extra_life();
        }
    }

    fn erode_bunkers(&mut self, px: i32, py: i32, r: i32) -> bool {
        let mut hit = false;
        for (bi, b) in self.bunkers.iter_mut().enumerate() {
            let bx = 30 + (bi as i32) * 46;
            let by = 196;
            let lx = px - bx;
            let ly = py - by;
            if lx >= 0 && lx < BUNKER_W as i32 && ly >= 0 && ly < BUNKER_H as i32 {
                if b[ly as usize * BUNKER_W + lx as usize] != 0 {
                    hit = true;
                }
            }
            if hit {
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx * dx + dy * dy <= r * r + 1 {
                            let ex = lx + dx;
                            let ey = ly + dy;
                            if ex >= 0 && ex < BUNKER_W as i32 && ey >= 0 && ey < BUNKER_H as i32 {
                                b[ey as usize * BUNKER_W + ex as usize] = 0;
                            }
                        }
                    }
                }
                return true;
            }
        }
        false
    }

    fn step_march(&mut self, attract: bool) {
        let alive_count = self.aliens.iter().filter(|a| a.alive).count();
        if alive_count == 0 {
            return;
        }
        let mut hit_edge = false;
        for a in &self.aliens {
            if a.alive {
                if self.alien_dir > 0 && a.x >= W - 22 {
                    hit_edge = true;
                    break;
                }
                if self.alien_dir < 0 && a.x <= 8 {
                    hit_edge = true;
                    break;
                }
            }
        }
        if hit_edge {
            self.alien_dir = -self.alien_dir;
            for a in &mut self.aliens {
                a.y += 8;
            }
        } else {
            let dx = self.alien_dir * 3;
            for a in &mut self.aliens {
                a.x += dx;
            }
        }
        // Shave bunkers if aliens descend into them
        for a in &self.aliens {
            if a.alive && a.y + 8 >= 196 {
                for (bi, b) in self.bunkers.iter_mut().enumerate() {
                    let bx = 30 + (bi as i32) * 46;
                    let by = 196;
                    for ay in a.y..a.y + 8 {
                        for ax in a.x..a.x + 12 {
                            let lx = ax - bx;
                            let ly = ay - by;
                            if lx >= 0 && lx < BUNKER_W as i32 && ly >= 0 && ly < BUNKER_H as i32 {
                                b[ly as usize * BUNKER_W + lx as usize] = 0;
                            }
                        }
                    }
                }
            }
        }
        self.alien_anim = !self.alien_anim;
        if !attract {
            let bass = [98.0, 87.3, 82.4, 73.4];
            let f = bass[self.march_note_idx % 4];
            self.march_note_idx += 1;
            self.synth.play(SynthWave::Square, f, f * 0.96, 0.14, 0.075);
        }
    }

    fn step_sim(&mut self, dt: f32, attract: bool, ctx: &mut GameContext<'_>) {
        self.pop_timer = (self.pop_timer - dt).max(0.0);

        // Player control / attract demo
        if attract {
            self.player_x = 105.0 + (self.frame as f32 * 0.04).sin() * 68.0;
            if !self.shot_active && self.frame % 36 == 0 {
                self.shot_active = true;
                self.shot_x = self.player_x + 6.0;
                self.shot_y = 216.0;
            }
        } else {
            let mut mx = 0.0f32;
            if ctx.input.left {
                mx -= 1.0;
            }
            if ctx.input.right {
                mx += 1.0;
            }
            if mx == 0.0 && ctx.input.axis_x.abs() > 0.18 {
                mx = ctx.input.axis_x;
            }
            self.player_x = (self.player_x + mx * 92.0 * dt).clamp(10.0, (W - 23) as f32);

            if (ctx.input.action1 || ctx.input.action1_just || ctx.input.pointer_click)
                && !self.shot_active
            {
                self.shot_active = true;
                self.shot_x = self.player_x + 6.0;
                self.shot_y = 216.0;
                self.shots_fired += 1;
                self.synth.sfx_laser();
            }
        }

        // Player laser update
        let mut pts_add = 0u64;
        if self.shot_active {
            self.shot_y -= 235.0 * dt;
            if self.shot_y < 32.0 {
                self.shot_active = false;
            } else if self.erode_bunkers(self.shot_x as i32, self.shot_y as i32, 2) {
                self.shot_active = false;
            } else if self.ufo_active
                && self.shot_y <= 46.0
                && self.shot_y >= 34.0
                && self.shot_x >= self.ufo_x
                && self.shot_x <= self.ufo_x + 16.0
            {
                self.shot_active = false;
                self.ufo_active = false;
                // Classic Space Invaders 15-entry shot counter lookup!
                const UFO_SCORES: [u64; 15] = [
                    100, 50, 50, 100, 150, 100, 100, 50, 300, 100, 100, 100, 50, 150, 100,
                ];
                let pts = UFO_SCORES[self.shots_fired % UFO_SCORES.len()];
                if !attract {
                    pts_add += pts;
                    self.synth.sfx_explosion(true);
                    ctx.rumble(0.5, 0.5, 120);
                }
                self.pop_timer = 0.85;
                self.pop_x = self.ufo_x as i32;
                self.pop_y = 37;
                self.pop_text = format!("{}", pts);
            } else {
                let mut hit_pos = None;
                for a in &mut self.aliens {
                    if a.alive
                        && self.shot_x >= a.x as f32
                        && self.shot_x <= (a.x + 12) as f32
                        && self.shot_y >= a.y as f32
                        && self.shot_y <= (a.y + 8) as f32
                    {
                        a.alive = false;
                        self.shot_active = false;
                        if !attract {
                            pts_add += match a.row {
                                0 => 30,
                                1 | 2 => 20,
                                _ => 10,
                            };
                            self.synth.sfx_hit();
                            ctx.rumble(0.2, 0.2, 50);
                        }
                        hit_pos = Some((a.x, a.y));
                        break;
                    }
                }
                if let Some((hx, hy)) = hit_pos {
                    self.pop_timer = 0.16;
                    self.pop_x = hx;
                    self.pop_y = hy;
                    self.pop_text = "*".to_string();
                }
            }
        }
        if pts_add > 0 {
            self.add_score(pts_add);
        }

        // March step speed scales smoothly from 55 aliens down to 1 frantic alien
        let alive_count = self.aliens.iter().filter(|a| a.alive).count();
        self.march_timer -= dt;
        if self.march_timer <= 0.0 && alive_count > 0 {
            let interval = (0.045 + (alive_count as f32 / 55.0).powf(1.25) * 0.58)
                * (1.0 - (self.wave.min(6) as f32 - 1.0) * 0.05);
            self.march_timer = interval.max(0.035);
            self.step_march(attract);
        }

        // UFO spawn
        if !attract {
            if !self.ufo_active {
                self.ufo_timer -= dt;
                if self.ufo_timer <= 0.0 && alive_count >= 6 {
                    self.ufo_active = true;
                    let from_left = self.shots_fired % 2 == 0;
                    self.ufo_x = if from_left { -16.0 } else { W as f32 };
                    self.ufo_dir = if from_left { 1.0 } else { -1.0 };
                }
            } else {
                self.ufo_x += self.ufo_dir * 46.0 * dt;
                self.ufo_snd_timer -= dt;
                if self.ufo_snd_timer <= 0.0 {
                    self.ufo_snd_timer = 0.16;
                    self.synth.play(SynthWave::Triangle, 520.0, 680.0, 0.08, 0.14);
                }
                if self.ufo_x < -20.0 || self.ufo_x > (W + 16) as f32 {
                    self.ufo_active = false;
                    self.ufo_timer = self.rng.range_f32(14.0, 22.0);
                }
            }
        }

        // Alien firing (bottom-most alive invader in column)
        self.enemy_fire_timer -= dt;
        if self.enemy_fire_timer <= 0.0 && self.enemy_shots.len() < 3 && alive_count > 0 {
            self.enemy_fire_timer = (0.35 + (alive_count as f32 / 55.0) * 0.55).max(0.25);
            let mut cols: Vec<(i32, i32)> = Vec::new();
            for col in 0..11 {
                if let Some(a) = self
                    .aliens
                    .iter()
                    .filter(|a| a.alive && a.col == col)
                    .max_by_key(|a| a.row)
                {
                    cols.push((a.x + 5, a.y + 9));
                }
            }
            if !cols.is_empty() {
                let pick = if self.rng.chance(0.45) {
                    *cols
                        .iter()
                        .min_by_key(|&&(x, _)| (x - self.player_x as i32).abs())
                        .unwrap()
                } else {
                    cols[self.rng.range_usize(cols.len())]
                };
                self.enemy_shots.push(EnemyShot {
                    x: pick.0 as f32,
                    y: pick.1 as f32,
                    kind: self.rng.range_i32(0, 3) as u8,
                });
            }
        }

        let mut hit_player = false;
        let drained_shots = std::mem::take(&mut self.enemy_shots);
        let mut keep = Vec::with_capacity(drained_shots.len());
        for mut es in drained_shots {
            es.y += 108.0 * dt;
            if self.shot_active && (es.x - self.shot_x).abs() < 3.5 && (es.y - self.shot_y).abs() < 6.0 {
                self.shot_active = false;
                continue;
            }
            if self.erode_bunkers(es.x as i32, es.y as i32, 2) {
                continue;
            }
            if !attract
                && es.y >= 220.0
                && es.y <= 228.0
                && es.x >= self.player_x
                && es.x <= self.player_x + 13.0
            {
                hit_player = true;
                continue;
            }
            if es.y < 238.0 {
                keep.push(es);
            }
        }
        self.enemy_shots = keep;

        if !attract {
            let landed = self.aliens.iter().any(|a| a.alive && a.y + 8 >= 220);
            if landed {
                self.lives = 0;
                self.phase = Phase::GameOver;
                self.timer = 3.0;
                self.synth.sfx_game_over();
            } else if hit_player {
                self.lives -= 1;
                self.synth.sfx_explosion(true);
                ctx.rumble(0.85, 0.5, 250);
                if self.lives <= 0 {
                    self.phase = Phase::GameOver;
                    self.timer = 3.0;
                    self.synth.sfx_game_over();
                } else {
                    self.phase = Phase::PlayerHit;
                    self.timer = 1.2;
                }
            } else if alive_count == 0 {
                self.phase = Phase::WaveClear;
                self.timer = 1.4;
                self.synth.sfx_powerup();
            }
        } else if alive_count < 12 {
            self.spawn_wave(1);
        }
    }
}

impl ArcadeGame for SpaceInvadersGame {
    fn id(&self) -> GameId {
        GameId::SpaceInvaders
    }

    fn reset(&mut self) {
        self.rng = Rng::new(0x1978_59AC);
        self.synth.clear();
        self.tracker.reset();
        self.phase = Phase::Attract;
        self.timer = 0.0;
        self.score = 0;
        self.next_extra = 1500;
        self.lives = 3;
        self.wave = 1;
        self.player_x = 105.0;
        self.shots_fired = 0;
        self.build_bunkers();
        self.spawn_wave(1);
    }

    fn update(&mut self, ctx: &mut GameContext<'_>) -> arcade_core::FrameStatus {
        self.frame = self.frame.wrapping_add(1);
        let dt = ctx.dt.min(0.05);

        match self.phase {
            Phase::Attract => {
                self.step_sim(dt, true, ctx);
                if wants_start(ctx) {
                    self.start_game();
                }
            }
            Phase::Playing => self.step_sim(dt, false, ctx),
            Phase::PlayerHit => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.enemy_shots.clear();
                    self.player_x = 105.0;
                    self.phase = Phase::Playing;
                }
            }
            Phase::WaveClear => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.wave += 1;
                    self.build_bunkers();
                    self.spawn_wave(self.wave);
                    self.phase = Phase::Playing;
                }
            }
            Phase::GameOver => {
                self.timer -= dt;
                if wants_start(ctx) {
                    self.start_game();
                } else if self.timer <= 0.0 {
                    self.phase = Phase::Attract;
                    self.spawn_wave(1);
                }
            }
        }

        self.synth.render_ctx(ctx);
        let in_game = !matches!(self.phase, Phase::Attract | Phase::GameOver);
        self.tracker.build_status(self.score, self.wave, self.lives, in_game)
    }

    fn render(&self, canvas: &mut Canvas, profile: ControllerProfileKind) {
        canvas.clear(Color::rgb(3, 4, 10));

        // Top HUD
        draw_shadow_text(canvas, 8, 8, &format!("1UP {:04}", self.score), Color::rgb(240, 248, 255), 1);
        draw_shadow_text(canvas, 128, 8, &format!("WV {:02}", self.wave), Color::rgb(130, 230, 255), 1);

        // Red UFO zone
        if self.ufo_active {
            draw_rom_1bpp_16(canvas, &INV_UFO, self.ufo_x as i32, 34, 1, Color::rgb(255, 65, 90));
        }

        // Aliens (authentic Taito cellophane color overlay bands)
        let green = Color::rgb(65, 255, 110);
        for a in &self.aliens {
            if !a.alive {
                continue;
            }
            let rows: &[u16; 8] = match a.row {
                0 => if self.alien_anim { &INV_SQUID_0 } else { &INV_SQUID_1 },
                1 | 2 => if self.alien_anim { &INV_CRAB_0 } else { &INV_CRAB_1 },
                _ => if self.alien_anim { &INV_OCTOPUS_0 } else { &INV_OCTOPUS_1 },
            };
            let col = if a.y >= 184 {
                green
            } else if a.y < 52 {
                Color::rgb(255, 80, 100)
            } else {
                match a.row {
                    0 => Color::rgb(255, 120, 225),
                    1 | 2 => Color::rgb(130, 240, 255),
                    _ => Color::rgb(235, 248, 255),
                }
            };
            draw_rom_1bpp_16(canvas, rows, a.x - 2, a.y, 1, col);
        }

        // Green overlay zone: bunkers + player + baseline
        for (bi, b) in self.bunkers.iter().enumerate() {
            let bx = 30 + (bi as i32) * 46;
            let by = 196;
            for y in 0..BUNKER_H {
                for x in 0..BUNKER_W {
                    if b[y * BUNKER_W + x] != 0 {
                        canvas.set_px(bx + x as i32, by + y as i32, green);
                    }
                }
            }
        }

        if self.phase != Phase::PlayerHit || (self.frame % 4) < 2 {
            draw_rom_1bpp_16(canvas, &INV_CANNON, self.player_x as i32 - 1, 220, 1, green);
        }

        if self.shot_active {
            let c = if self.shot_y < 52.0 {
                Color::rgb(255, 80, 100)
            } else if self.shot_y > 190.0 {
                green
            } else {
                Color::rgb(255, 255, 200)
            };
            canvas.fill_rect(self.shot_x as i32, self.shot_y as i32, 1, 5, c);
        }

        for es in &self.enemy_shots {
            let wob = if ((self.frame / 4 + es.kind as u32) % 2) == 0 { -1 } else { 1 };
            let col = if es.y > 190.0 { green } else { Color::rgb(255, 225, 130) };
            canvas.fill_rect(es.x as i32, es.y as i32, 1, 3, col);
            canvas.set_px(es.x as i32 + wob, es.y as i32 + 1, col);
            canvas.set_px(es.x as i32 - wob, es.y as i32 + 3, col);
        }

        if self.pop_timer > 0.0 {
            if self.pop_text == "*" {
                draw_rom_1bpp_16(canvas, &INV_ALIEN_EXP, self.pop_x - 2, self.pop_y, 1, Color::rgb(255, 225, 110));
            } else {
                draw_shadow_text(canvas, self.pop_x, self.pop_y, &self.pop_text, Color::rgb(255, 190, 95), 1);
            }
        }

        // Ground baseline + remaining lives
        canvas.fill_rect(4, 238, W - 8, 1, green);
        draw_shadow_text(canvas, 8, 243, &format!("{}", self.lives.max(0)), Color::rgb(230, 250, 235), 1);
        for i in 0..(self.lives - 1).clamp(0, 5) {
            draw_rom_1bpp_16(canvas, &INV_CANNON, 27 + i * 16, 243, 1, green);
        }
        draw_shadow_text(canvas, 132, 243, "FREE PLAY", Color::rgb(255, 225, 100), 1);

        if self.phase == Phase::Attract {
            if (self.frame % 480) < 280 {
                canvas.fill_rect(8, 28, W - 16, 206, Color::rgba(4, 6, 16, 238));
                canvas.stroke_rect(8, 28, W - 16, 206, Color::rgb(70, 240, 120));
                draw_shadow_text_centered(canvas, 38, "SPACE INVADERS", Color::rgb(95, 255, 130), 2);
                draw_shadow_text_centered(canvas, 62, "* SCORE ADVANCE TABLE *", Color::rgb(240, 245, 255), 1);

                draw_rom_1bpp_16(canvas, &INV_UFO, 44, 82, 1, Color::rgb(255, 65, 90));
                draw_shadow_text(canvas, 68, 82, "=? MYSTERY", Color::rgb(255, 95, 115), 1);

                draw_rom_1bpp_16(canvas, &INV_SQUID_0, 44, 102, 1, Color::rgb(255, 110, 220));
                draw_shadow_text(canvas, 68, 102, "=30 POINTS", Color::rgb(255, 145, 235), 1);

                draw_rom_1bpp_16(canvas, &INV_CRAB_0, 44, 120, 1, Color::rgb(120, 240, 255));
                draw_shadow_text(canvas, 68, 120, "=20 POINTS", Color::rgb(130, 240, 255), 1);

                draw_rom_1bpp_16(canvas, &INV_OCTOPUS_0, 44, 138, 1, Color::rgb(225, 245, 255));
                draw_shadow_text(canvas, 68, 138, "=10 POINTS", Color::rgb(225, 245, 255), 1);

                draw_shadow_text_centered(
                    canvas,
                    166,
                    &format!("MOVE + FIRE ({})", profile.button_labels().action1),
                    Color::rgb(170, 220, 255),
                    1,
                );
                if (self.frame % 48) < 36 {
                    draw_shadow_text_centered(
                        canvas,
                        190,
                        &profile_start_hint(profile),
                        Color::rgb(255, 235, 120),
                        1,
                    );
                }
            } else {
                canvas.fill_rect(14, 156, W - 28, 36, Color::rgba(8, 10, 22, 220));
                draw_shadow_text_centered(canvas, 161, "SPACE INVADERS", Color::rgb(100, 255, 135), 1);
                if (self.frame % 48) < 36 {
                    draw_shadow_text_centered(
                        canvas,
                        176,
                        &profile_start_hint(profile),
                        Color::rgb(255, 235, 120),
                        1,
                    );
                }
            }
        } else if self.phase == Phase::GameOver {
            draw_shadow_text_centered(canvas, 118, "GAME OVER", Color::rgb(255, 85, 95), 2);
            draw_shadow_text_centered(
                canvas,
                142,
                &profile_start_hint(profile),
                Color::rgb(255, 230, 120),
                1,
            );
        }

        let mut gpu = crate::gpu_shared::GpuAccelerator::new();
        gpu.process_rgba_frame(&mut canvas.pixels, canvas.width, canvas.height, false);
    }
}
