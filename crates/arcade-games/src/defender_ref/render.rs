//! Software renderer: draws the 292x240 visible window of the arcade's bitmap.
//!
//! All drawing uses bitmap coordinates; `put_pixel` applies the visible-area offset.

use super::assets::{
    glyph, glyph_advance, Sprite4, BAITER_FRAMES, BASE_PALETTE, BOMBER_FRAMES, HUMANOID_FRAMES,
    LANDER_FRAMES, MINE_FRAMES, POD_FRAMES, SPR_LIFE_ICON, SPR_MUTANT, SPR_SCORE_500,
    SPR_SHIP_LEFT, SPR_SHIP_RIGHT, SPR_SMART_BOMB, SPR_SWARMER,
};
use super::engine::{
    world_to_screen_x, DefenderGame, EnemyKind, GameMode, HumanoidState, APPEAR_FRAMES,
    BURST_FRAMES, PLAYFIELD_TOP, SCREEN_HEIGHT, SCREEN_WIDTH, VIEW_X, VIEW_Y, WORLD_WIDTH,
};

type Rgb = [u8; 3];

const WHITE: Rgb = [255, 255, 255];
const YELLOW: Rgb = [255, 255, 0];
const RED: Rgb = [255, 0, 0];

/// Attract timeline (frames): logo page, Hall of Fame, then the scanner demonstration.
const LOGO_PAGE: u32 = 840;
const FAME_PAGE: u32 = 600;
const DEMO_PAGE: u32 = 2640;
pub const ATTRACT_LOOP: u32 = LOGO_PAGE + FAME_PAGE + DEMO_PAGE;

/// The color wheel shared by text, laser beams and the logo; one step per two frames.
const COLOR_CYCLE: [Rgb; 31] = [
    [81, 38, 255], [81, 118, 255], [0, 174, 255], [0, 255, 255], [81, 255, 255],
    [118, 255, 255], [174, 255, 255], [255, 255, 255], [255, 255, 160], [255, 255, 0],
    [174, 255, 0], [118, 255, 0], [81, 255, 0], [0, 255, 0], [38, 255, 0],
    [81, 255, 0], [118, 255, 0], [137, 255, 0], [174, 255, 0], [217, 255, 0],
    [255, 255, 0], [255, 217, 0], [255, 174, 0], [255, 118, 0], [255, 81, 0],
    [255, 0, 0], [255, 0, 95], [255, 0, 160], [255, 0, 255], [174, 0, 255],
    [118, 38, 255],
];

const STAR_COLORS: [Rgb; 6] = [
    [255, 0, 0], [174, 81, 0], [0, 174, 0], [137, 137, 160], [255, 174, 0], [38, 0, 160],
];

/// Scanner frame color for each attack wave.
const BORDER_COLORS: [Rgb; 6] = [
    [38, 0, 160], [0, 174, 0], [255, 0, 0], [217, 81, 0], [255, 174, 0], [137, 0, 160],
];

/// Which stretches of a laser's trail survive as it dissolves (64-pixel repeat).
const TRAIL_MASK: u64 = 0b1111_0110_1100_1000_1101_1101_0101_1001_1011_0111_0111_0100_0001_0100_1110_1101;

fn color_cycle(frame: u64) -> Rgb {
    COLOR_CYCLE[(frame / 2) as usize % COLOR_CYCLE.len()]
}

/// Resolves a 4-bit color at a moment in time.
fn palette(idx: u8, frame: u64) -> Rgb {
    const FLASH: [Rgb; 4] = [WHITE, [255, 0, 255], [255, 255, 0], [38, 118, 255]];
    const CHASE: [Rgb; 3] = [[255, 0, 0], [255, 174, 0], [38, 0, 255]];
    match idx {
        0xA => color_cycle(frame),
        0xC => FLASH[(frame / 6) as usize % 4],
        0xD..=0xF => CHASE[(usize::from(idx) + (frame / 5) as usize) % 3],
        _ => BASE_PALETTE[usize::from(idx) & 15],
    }
}

/// Current animation frame of an enemy.
pub(crate) fn enemy_sprite(kind: EnemyKind, tick: u64) -> Sprite4 {
    match kind {
        EnemyKind::Lander => LANDER_FRAMES[(tick / 6 % 3) as usize],
        EnemyKind::Mutant => SPR_MUTANT,
        EnemyKind::Bomber => BOMBER_FRAMES[(tick / 5 % 4) as usize],
        EnemyKind::Pod => POD_FRAMES[0],
        EnemyKind::Swarmer => SPR_SWARMER,
        EnemyKind::Baiter => BAITER_FRAMES[(tick / 6 % 3) as usize],
    }
}

/// Upper / lower colors of an enemy's scanner blip.
fn blip_colors(kind: EnemyKind) -> (Rgb, Rgb) {
    let c = |i: usize| BASE_PALETTE[i];
    match kind {
        EnemyKind::Lander => (c(4), c(3)),
        EnemyKind::Mutant => (WHITE, c(3)),
        EnemyKind::Bomber => (c(8), c(8)),
        EnemyKind::Pod => (WHITE, c(8)),
        EnemyKind::Swarmer => (c(2), c(4)),
        EnemyKind::Baiter => (c(3), c(3)),
    }
}

/// Bitmap column on the scanner; the view brackets sit in its middle.
fn scanner_x(world_x: f32, camera_x: f32) -> i32 {
    let rel = (world_x - camera_x + WORLD_WIDTH * 0.5 - 152.0).rem_euclid(WORLD_WIDTH);
    96 + (rel / 16.0) as i32
}

fn scanner_y(y: f32) -> i32 {
    VIEW_Y + (y / 8.0) as i32
}

fn ridge_scanner_y(y: f32) -> i32 {
    VIEW_Y + 31 - ((225.0 - y) / 7.0).round() as i32
}

/// The logo as (x, y, is_face) pixels: block capitals leaning back in perspective,
/// extruded downward.
fn logo_pixels() -> Vec<(i32, i32, bool)> {
    const LETTERS: [[&str; 6]; 8] = [
        ["#####.", "##..##", "##..##", "##..##", "##..##", "#####."],
        ["######", "##....", "#####.", "##....", "##....", "######"],
        ["######", "##....", "#####.", "##....", "##....", "##...."],
        ["######", "##....", "#####.", "##....", "##....", "######"],
        ["##..##", "###.##", "######", "##.###", "##..##", "##..##"],
        ["#####.", "##..##", "##..##", "##..##", "##..##", "#####."],
        ["######", "##....", "#####.", "##....", "##....", "######"],
        ["#####.", "##..##", "##..##", "#####.", "##.##.", "##..##"],
    ];
    const W: i32 = 118;
    const H: i32 = 18;
    const DEPTH: i32 = 6;
    let face = |x: i32, y: i32| -> bool {
        if !(0..H).contains(&y) {
            return false;
        }
        // Undo the perspective: the top edge is 70% as wide as the bottom.
        let k = 0.70 + 0.30 * y as f32 / (H - 1) as f32;
        let u = (x as f32 + 0.5 - W as f32 / 2.0) / k + W as f32 / 2.0;
        if !(0.0..W as f32).contains(&u) {
            return false;
        }
        let cell = W as f32 / 8.0;
        let col = ((u % cell) / (cell - 1.2) * 6.0) as usize;
        let row = LETTERS[(u / cell) as usize][(y * 6 / H) as usize].as_bytes();
        row.get(col) == Some(&b'#')
    };
    let mut out = Vec::with_capacity(2600);
    for y in 0..H + DEPTH {
        for x in 0..W {
            if face(x, y) {
                out.push((x, y, true));
            } else if (1..=DEPTH).any(|d| face(x, y - d)) {
                out.push((x, y, false));
            }
        }
    }
    out
}

impl DefenderGame {
    pub fn render(&mut self) {
        let tick = self.frame_count;
        let backdrop = if self.planet_timer > 0 && (tick / 5) % 3 == 0 {
            color_cycle(tick * 7)
        } else if self.flash_timer > 0 && (self.flash_timer / 2) % 2 == 0 {
            WHITE
        } else {
            [0, 0, 0]
        };
        for px in self.framebuffer.chunks_exact_mut(4) {
            px.copy_from_slice(&[backdrop[0], backdrop[1], backdrop[2], 255]);
        }

        match self.mode {
            GameMode::Attract => self.render_attract(),
            GameMode::HighScoreEntry => self.render_initials(),
            GameMode::WaveBonus => {
                self.render_hud(true);
                self.render_wave_bonus();
            }
            GameMode::GameOver => {
                self.render_hud(true);
                if self.num_players == 2 {
                    let who = format!("PLAYER {}", self.current_player + 1);
                    self.draw_text_centered(118, &who, color_cycle(tick));
                }
                self.draw_text_centered(136, "GAME OVER", color_cycle(tick));
            }
            _ => self.render_playfield(),
        }
    }

    fn render_playfield(&mut self) {
        let tick = self.frame_count;
        let cam = self.camera_x;
        let between_turns = self.mode == GameMode::PlayerBanner;

        self.draw_stars();
        if !self.cur_player().planet_destroyed {
            self.draw_terrain(cam);
        }
        if !between_turns {
            self.draw_actors(cam);
        }
        self.draw_beams();
        self.draw_ship();
        self.draw_sparks(cam);
        self.render_hud(!between_turns);

        if between_turns && self.num_players == 2 {
            let who = format!("PLAYER {}", self.current_player + 1);
            self.draw_text_centered(100, &who, color_cycle(tick));
        }
    }

    fn draw_stars(&mut self) {
        for s in self.stars.clone() {
            if s.lit {
                self.put_pixel(s.x as i32, s.y as i32, STAR_COLORS[usize::from(s.color) % 6]);
            }
        }
    }

    fn draw_terrain(&mut self, cam: f32) {
        let first = cam as usize;
        for sx in 0..304 {
            let y = self.terrain[(first + sx) % self.terrain.len()];
            self.put_pixel(sx as i32, y as i32, BASE_PALETTE[7]);
        }
    }

    fn draw_actors(&mut self, cam: f32) {
        let tick = self.frame_count;
        let on_screen = |x: f32| {
            let sx = world_to_screen_x(x, cam);
            (-70.0..374.0).contains(&sx).then(|| sx.floor() as i32)
        };

        for h in self.cur_player().humanoids.clone() {
            if h.state != HumanoidState::Dead {
                if let Some(sx) = on_screen(h.x) {
                    let frame = if h.vx < 0.0 { 1 } else { 0 };
                    self.blit_sprite(sx, h.y as i32, HUMANOID_FRAMES[frame]);
                }
            }
        }
        for e in self.cur_player().enemies.clone() {
            let Some(sx) = on_screen(e.x) else { continue };
            let sprite = enemy_sprite(e.kind, tick + u64::from(e.id) * 5);
            if e.warp_timer > 0 {
                self.draw_fragments(sx, e.y as i32, sprite, e.warp_timer.min(APPEAR_FRAMES));
            } else {
                self.blit_sprite(sx, e.y as i32, sprite);
            }
        }
        for b in self.bursts.clone() {
            if let Some(sx) = on_screen(b.x) {
                self.draw_fragments(sx, b.y as i32, b.sprite, b.age);
            }
        }
        for s in self.shots.clone() {
            if let Some(sx) = on_screen(s.x) {
                let sprite = MINE_FRAMES[((tick / 6) % 2) as usize];
                let tint = if s.is_mine { None } else { Some(WHITE) };
                self.blit_tinted(sx - 1, s.y as i32 - 1, sprite, tint);
            }
        }
        for p in self.popups.clone() {
            if let Some(sx) = on_screen(p.x) {
                self.blit_sprite(sx, p.y as i32, p.sprite);
            }
        }
    }

    fn draw_beams(&mut self) {
        let color = color_cycle(self.frame_count);
        for l in self.lasers.clone() {
            self.draw_beam(l.tail as i32, l.head as i32, l.y as i32, color);
        }
    }

    /// A beam is solid behind its white tip and crumbles toward its tail.
    fn draw_beam(&mut self, tail: i32, head: i32, y: i32, color: Rgb) {
        let dir = (head - tail).signum();
        let length = (head - tail).abs();
        let solid = 8 + length / 3;
        for d in 0..=length {
            let x = tail + d * dir;
            if x < 0 || x >= 304 {
                continue;
            }
            let from_head = length - d;
            if from_head < 2 {
                self.put_pixel(x, y, WHITE);
            } else if from_head < solid || (TRAIL_MASK >> (x & 63)) & 1 == 1 {
                self.put_pixel(x, y, color);
            }
        }
    }

    fn draw_ship(&mut self) {
        let visible = match self.mode {
            GameMode::Playing => self.hyper_timer == 0,
            GameMode::PlayerBanner => true,
            GameMode::PlayerDeath => self.ship_flashing(),
            _ => false,
        };
        if !visible {
            return;
        }
        let (x, y) = (self.camera_lead as i32, self.ship_y as i32);
        if self.ship_flashing() {
            const FLASH: [Rgb; 3] = [RED, YELLOW, WHITE];
            let tint = FLASH[usize::from(self.death_age() / 5) % 3];
            let sprite = if self.ship_facing > 0.0 { SPR_SHIP_RIGHT } else { SPR_SHIP_LEFT };
            self.blit_tinted(x, y, sprite, Some(tint));
        } else {
            self.draw_ship_at(x, y, self.ship_facing > 0.0, self.ship_thrusting);
        }
    }

    fn draw_ship_at(&mut self, x: i32, y: i32, facing_right: bool, thrusting: bool) {
        self.blit_sprite(x, y, if facing_right { SPR_SHIP_RIGHT } else { SPR_SHIP_LEFT });
        // The exhaust always flickers; thrust makes it long.
        const FLAME: [Rgb; 5] = [RED, YELLOW, [255, 174, 0], [38, 0, 160], [0, 174, 0]];
        let length = if thrusting { 6 } else { 2 };
        for row in 1..5 {
            for d in 0..length {
                let h = (self.frame_count / 2)
                    .wrapping_mul(0x9E37_79B9)
                    .wrapping_add((row * 131 + d * 57) as u64)
                    .wrapping_mul(0x85EB_CA6B)
                    >> 13;
                if h % 8 < 5 && d < length - ((h >> 4) % 2) as i32 {
                    let px = if facing_right { x - d } else { x + 15 + d };
                    self.put_pixel(px, y + row, FLAME[(h >> 7) as usize % 5]);
                }
            }
        }
    }

    fn draw_sparks(&mut self, cam: f32) {
        if self.particles.is_empty() {
            return;
        }
        // White hot, cooling through yellow to dark red.
        let color = match self.death_age() {
            0..=80 => WHITE,
            81..=105 => YELLOW,
            106..=118 => [255, 118, 0],
            119..=132 => [217, 0, 0],
            _ => [118, 0, 0],
        };
        for p in self.particles.clone() {
            if p.y < PLAYFIELD_TOP {
                continue;
            }
            let (x, y) = (world_to_screen_x(p.x, cam) as i32, p.y as i32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                self.put_pixel(x + dx, y + dy, color);
            }
        }
    }

    /// Draws a sprite broken into 2x2 blocks spread `age` steps apart.
    fn draw_fragments(&mut self, x: i32, y: i32, sprite: Sprite4, age: u16) {
        let spread = 1.0 + f32::from(age.min(BURST_FRAMES)) * 0.65;
        let (cx, cy) = (sprite.w as f32 / 2.0, sprite.h as f32 / 2.0);
        let tick = self.frame_count;
        for r in 0..sprite.h {
            for c in 0..sprite.w {
                let idx = sprite.pixels[r * sprite.w + c];
                if idx == 0 {
                    continue;
                }
                let (bx, by) = ((c / 2 * 2) as f32, (r / 2 * 2) as f32);
                let px = x as f32 + cx + (bx - cx) * spread + (c % 2) as f32;
                let py = y as f32 + cy + (by - cy) * spread + (r % 2) as f32;
                if py >= PLAYFIELD_TOP {
                    self.put_pixel(px as i32, py as i32, palette(idx, tick));
                }
            }
        }
    }

    // ---- Heads-up display -------------------------------------------------

    fn draw_scanner_frame(&mut self, border: Rgb) {
        for x in VIEW_X..VIEW_X + SCREEN_WIDTH as i32 {
            self.put_pixel(x, VIEW_Y + 33, border);
            self.put_pixel(x, VIEW_Y + 34, border);
        }
        for x in 94..226 {
            self.put_pixel(x, VIEW_Y, border);
        }
        for y in VIEW_Y..VIEW_Y + 33 {
            for x in [94, 95, 224, 225] {
                self.put_pixel(x, y, border);
            }
        }
        for x in 152..168 {
            for y in [0, 1, 33, 34] {
                self.put_pixel(x, VIEW_Y + y, WHITE);
            }
        }
        for y in [2, 3, 31, 32] {
            self.put_pixel(152, VIEW_Y + y, WHITE);
            self.put_pixel(167, VIEW_Y + y, WHITE);
        }
    }

    fn draw_scanner_terrain(&mut self, cam: f32) {
        for i in (0..self.terrain.len()).step_by(16) {
            let x = scanner_x(i as f32, cam);
            // Average each column's span so the one-pixel zigzag does not alias.
            let mean = self.terrain[i..i + 16].iter().sum::<f32>() / 16.0;
            self.put_pixel(x, ridge_scanner_y(mean), BASE_PALETTE[7]);
        }
    }

    fn blip(&mut self, x: i32, y: i32, upper: Rgb, lower: Rgb) {
        for dx in 0..2 {
            self.put_pixel(x + dx, y, upper);
            self.put_pixel(x + dx, y + 1, lower);
        }
    }

    fn ship_blip(&mut self, x: i32, y: i32) {
        for (dx, dy) in [(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)] {
            self.put_pixel(x + dx, y + dy, WHITE);
        }
    }

    fn render_hud(&mut self, show_actors: bool) {
        let tick = self.frame_count;
        for y in VIEW_Y..VIEW_Y + 35 {
            for x in VIEW_X..VIEW_X + SCREEN_WIDTH as i32 {
                if self.planet_timer == 0 && self.flash_timer == 0 {
                    self.put_pixel(x, y, [0, 0, 0]);
                }
            }
        }
        let wave = self.cur_player().wave.max(1) as usize - 1;
        self.draw_scanner_frame(BORDER_COLORS[wave % BORDER_COLORS.len()]);

        // Both players' panels; the active score blinks (12 frames on, 8 off).
        for idx in 0..self.num_players as usize {
            let (lives, bombs, score) = {
                let p = &self.players[idx];
                (p.lives, p.smart_bombs, p.score)
            };
            let left = if idx == 0 { 0 } else { 214 };
            let spare = lives.saturating_sub(1).min(5);
            for i in 0..i32::from(spare) {
                self.blit_sprite(30 + left + i * 12, VIEW_Y + 13, SPR_LIFE_ICON);
            }
            for i in 0..i32::from(bombs.min(3)) {
                self.blit_sprite(82 + left, VIEW_Y + 20 + i * 4, SPR_SMART_BOMB);
            }
            let active = idx == self.current_player && self.mode != GameMode::GameOver;
            if !active || tick % 20 < 12 {
                let text = format!("{score:02}");
                let x = 79 + left - text.len() as i32 * 8;
                self.draw_text(x, VIEW_Y + 21, &text, color_cycle(tick));
            }
        }

        let cam = self.camera_x;
        if !self.cur_player().planet_destroyed {
            self.draw_scanner_terrain(cam);
        }
        if show_actors {
            for h in self.cur_player().humanoids.clone() {
                if h.state != HumanoidState::Dead {
                    let grey = BASE_PALETTE[6];
                    self.blip(scanner_x(h.x, cam), scanner_y(h.y), grey, grey);
                }
            }
            if self.mode != GameMode::WaveBonus {
                for e in self.cur_player().enemies.clone() {
                    let (a, b) = blip_colors(e.kind);
                    self.blip(scanner_x(e.x, cam), scanner_y(e.y), a, b);
                }
            }
        }
        if self.hyper_timer == 0 && self.mode != GameMode::GameOver {
            self.ship_blip(scanner_x(self.ship_x, cam), scanner_y(self.ship_y));
        }
    }

    fn render_wave_bonus(&mut self) {
        let wave = self.cur_player().wave;
        let bonus = self.bonus_per_humanoid();
        self.draw_text(112, 80, &format!("ATTACK WAVE {wave}"), YELLOW);
        self.draw_text(122, 96, "COMPLETED", YELLOW);
        self.draw_text(120, 144, &format!("BONUS X {bonus}"), YELLOW);
        for i in 0..self.bonus_shown {
            self.blit_sprite(120 + i as i32 * 8, 160, HUMANOID_FRAMES[1]);
        }
    }

    fn render_initials(&mut self) {
        let tick = self.frame_count;
        let Some(prompt) = self.hs_prompt.clone() else {
            return;
        };
        let color = color_cycle(tick);
        self.draw_text_centered(56, &format!("PLAYER {}", prompt.player_idx + 1), color);
        self.draw_text_centered(80, "YOU HAVE QUALIFIED FOR", color);
        self.draw_text_centered(94, "THE HALL OF FAME", color);
        self.draw_text_centered(120, "SELECT INITIALS WITH LEFT/RIGHT", color);
        self.draw_text_centered(134, "PRESS FIRE TO ENTER INITIAL", color);
        for (i, ch) in prompt.initials.iter().enumerate() {
            let x = 132 + i as i32 * 14;
            if i != prompt.cursor || (tick / 10) % 2 == 0 {
                self.draw_text(x, 168, &ch.to_string(), WHITE);
            }
            for dx in 0..7 {
                self.put_pixel(x - 1 + dx, 178, color);
            }
        }
    }

    // ---- Attract mode -----------------------------------------------------

    fn render_attract(&mut self) {
        let t = self.attract_frame;
        if t < LOGO_PAGE {
            self.render_logo_page(t);
        } else if t < LOGO_PAGE + FAME_PAGE {
            self.render_fame_page();
        } else {
            self.render_demo_page(t - LOGO_PAGE - FAME_PAGE);
        }
        self.draw_prompt();
    }

    fn draw_prompt(&mut self) {
        let color = color_cycle(self.frame_count);
        let text = if self.free_play {
            "FREE PLAY   PRESS START".to_string()
        } else {
            format!("CREDITS: {}", self.credits)
        };
        self.draw_text_centered(236, &text, color);
    }

    /// Rows of the logo fly in from far apart and lock together.
    fn draw_logo(&mut self, x0: i32, y0: i32, spread: f32, face: Rgb) {
        for (x, y, is_face) in logo_pixels() {
            let bx = (x / 2 * 2) as f32 - 59.0;
            let by = (y / 2 * 2) as f32 - 12.0;
            let px = x0 as f32 + 59.0 + bx * spread + (x % 2) as f32;
            let py = y0 as f32 + 12.0 + by * spread * spread + (y % 2) as f32;
            self.put_pixel(px as i32, py as i32, if is_face { face } else { RED });
        }
    }

    fn render_logo_page(&mut self, t: u32) {
        let settle = 120;
        let spread = 1.0 + (settle - t.min(settle)) as f32 / 14.0;
        // After locking in yellow the face snaps through colors, then to black.
        const FACES: [Rgb; 8] = [
            YELLOW, [255, 118, 0], [81, 38, 255], [0, 0, 0], [0, 255, 0], [81, 118, 255],
            [255, 0, 160], [0, 255, 255],
        ];
        let face = if t < settle + 60 {
            YELLOW
        } else {
            FACES[((t - settle) / 20) as usize % FACES.len()]
        };
        self.draw_logo(101, 124, spread, face);
    }

    fn render_fame_page(&mut self) {
        let color = color_cycle(self.frame_count / 4);
        self.draw_logo(101, 52, 1.0, YELLOW);
        self.draw_text_centered(82, "HALL OF FAME", color);
        for (x, heading) in [(56, "TODAYS"), (185, "ALL TIME")] {
            self.draw_text(x, 104, heading, color);
        }
        for x in [47, 184] {
            self.draw_text(x, 114, "GREATEST", color);
            for dx in 0..62 {
                self.put_pixel(x + dx, 123, color);
                self.put_pixel(x + dx, 124, color);
            }
        }
        for (i, e) in self.high_scores.clone().iter().enumerate() {
            let y = 134 + i as i32 * 10;
            let name: String = e.initials.iter().collect();
            let score = format!("{:>6}", e.score);
            for x in [36, 172] {
                self.draw_text(x, y, &format!("{}", i + 1), color);
                self.draw_text(x + 10, y, &name, color);
                self.draw_text(x + 42, y, &score, color);
            }
        }
    }

    /// Scripted lesson: a rescue, then each enemy shot down and added to the score table.
    fn render_demo_page(&mut self, t: u32) {
        let tick = self.frame_count;
        let text = color_cycle(tick / 4);
        let cam = 0.0;
        self.draw_stars();
        self.draw_terrain(cam);
        self.draw_scanner_frame(BORDER_COLORS[0]);
        self.draw_scanner_terrain(cam);
        self.draw_text(134, 48, "SCANNER", text);

        let ground = 224.0f32;
        let victim_x = 226.0f32;
        let ft = t as f32;
        let (mut ship_x, mut ship_y, mut right) = (48.0f32, 70.0f32, true);
        let mut victim_y = ground;

        // Act one: abduction, shot, catch and return.
        const GRAB: f32 = 330.0;
        const SHOOT: f32 = 545.0;
        const CATCH: f32 = 640.0;
        const DROP: f32 = 790.0;
        const HOME: f32 = 940.0;
        if ft < SHOOT + 12.0 {
            let lander_y = if ft < GRAB {
                44.0 + (ft / GRAB) * (ground - 56.0)
            } else {
                (ground - 12.0) - (ft - GRAB) * 0.62
            };
            if ft >= GRAB {
                victim_y = lander_y + 12.0;
            }
            if ft >= SHOOT {
                self.demo_beam(ship_x, 74.0, ft - SHOOT);
            }
            self.demo_actor(EnemyKind::Lander, victim_x - 3.0, lander_y);
        } else {
            let shot_y = (ground - 12.0) - (SHOOT + 12.0 - GRAB) * 0.62;
            let fall = ft - SHOOT - 12.0;
            if fall < f32::from(BURST_FRAMES) {
                let sprite = enemy_sprite(EnemyKind::Lander, 0);
                self.draw_fragments(victim_x as i32 - 3, shot_y as i32, sprite, fall as u16);
            }
            let fall_y = |f: f32| shot_y + 12.0 + f * f / 256.0;
            if ft < CATCH {
                let k = (ft - SHOOT - 12.0) / (CATCH - SHOOT - 12.0);
                ship_x += (victim_x - 6.0 - ship_x) * k;
                ship_y += (fall_y(CATCH - SHOOT - 12.0) - 8.0 - ship_y) * k;
                victim_y = fall_y(fall);
            } else {
                let catch_y = fall_y(CATCH - SHOOT - 12.0) - 8.0;
                ship_x = victim_x - 6.0;
                if ft < DROP {
                    let k = (ft - CATCH) / (DROP - CATCH);
                    ship_y = catch_y + (ground - 8.0 - catch_y) * k;
                    victim_y = ship_y + 8.0;
                    if ft < CATCH + 100.0 {
                        self.blit_sprite(victim_x as i32 - 8, catch_y as i32 - 12, SPR_SCORE_500);
                    }
                } else {
                    let k = ((ft - DROP) / (HOME - DROP)).min(1.0);
                    right = k >= 1.0;
                    ship_x += (34.0 - ship_x) * k;
                    ship_y = (ground - 8.0) + (58.0 - ground + 8.0) * k;
                    if ft < DROP + 100.0 {
                        let y = ground as i32 + 2;
                        self.blit_sprite(victim_x as i32 - 14, y, SPR_SCORE_500);
                    }
                }
            }
        }
        self.blit_sprite(victim_x as i32, victim_y as i32, HUMANOID_FRAMES[0]);
        let grey = BASE_PALETTE[6];
        self.blip(scanner_x(victim_x, cam), scanner_y(victim_y), grey, grey);

        // Act two: one enemy every 190 frames flies in, is shot, and joins the table.
        const TABLE: [(EnemyKind, &str, &str, i32, i32); 6] = [
            (EnemyKind::Lander, "LANDER", "150", 45, 96),
            (EnemyKind::Mutant, "MUTANT", "150", 111, 96),
            (EnemyKind::Baiter, "BAITER", "200", 180, 96),
            (EnemyKind::Bomber, "BOMBER", "250", 45, 152),
            (EnemyKind::Pod, "POD", "1000", 113, 152),
            (EnemyKind::Swarmer, "SWARMER", "150", 173, 152),
        ];
        const EACH: f32 = 190.0;
        for (i, (kind, name, points, x, y)) in TABLE.into_iter().enumerate() {
            let local = ft - HOME - i as f32 * EACH;
            if local < 0.0 {
                break;
            }
            let icon_x = x + (glyph_run(name) - 3) / 2 - 5;
            if local < 100.0 {
                let ex = 250.0 - local * 0.2;
                let ey = 130.0 - local * 0.68;
                self.demo_actor(kind, ex, ey);
                if local >= 78.0 {
                    self.demo_beam(ship_x, ship_y + 4.0, local - 78.0);
                }
            } else if local < 100.0 + f32::from(BURST_FRAMES) {
                let age = (local - 100.0) as u16;
                self.draw_fragments(230, 62, enemy_sprite(kind, 0), age);
                self.draw_fragments(icon_x, y, enemy_sprite(kind, 0), BURST_FRAMES - age);
            } else {
                self.demo_actor(kind, icon_x as f32, y as f32);
                self.draw_text(x, y + 15, name, text);
                let px = x + (glyph_run(name) - glyph_run(points)) / 2;
                self.draw_text(px, y + 25, points, text);
            }
        }

        self.draw_ship_at(ship_x as i32, ship_y as i32, right, false);
        self.ship_blip(scanner_x(ship_x, cam), scanner_y(ship_y));
    }

    fn demo_actor(&mut self, kind: EnemyKind, x: f32, y: f32) {
        self.blit_sprite(x as i32, y as i32, enemy_sprite(kind, self.frame_count));
        let (a, b) = blip_colors(kind);
        self.blip(scanner_x(x, 0.0), scanner_y(y), a, b);
    }

    fn demo_beam(&mut self, ship_x: f32, y: f32, age: f32) {
        let nose = ship_x + 16.0;
        let color = color_cycle(self.frame_count);
        self.draw_beam((nose + age * 2.0) as i32, (nose + 8.0 + age * 8.0) as i32, y as i32, color);
    }

    // ---- Primitives -------------------------------------------------------

    #[inline]
    fn put_pixel(&mut self, x: i32, y: i32, rgb: Rgb) {
        let (x, y) = (x - VIEW_X, y - VIEW_Y);
        if x < 0 || y < 0 || x >= SCREEN_WIDTH as i32 || y >= SCREEN_HEIGHT as i32 {
            return;
        }
        let off = (y as usize * SCREEN_WIDTH + x as usize) * 4;
        self.framebuffer[off..off + 3].copy_from_slice(&rgb);
    }

    fn blit_sprite(&mut self, x: i32, y: i32, sprite: Sprite4) {
        self.blit_tinted(x, y, sprite, None);
    }

    fn blit_tinted(&mut self, x: i32, y: i32, sprite: Sprite4, tint: Option<Rgb>) {
        let tick = self.frame_count;
        for (i, &idx) in sprite.pixels.iter().enumerate() {
            if idx != 0 {
                let color = tint.unwrap_or_else(|| palette(idx, tick));
                self.put_pixel(x + (i % sprite.w) as i32, y + (i / sprite.w) as i32, color);
            }
        }
    }

    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, rgb: Rgb) {
        let mut cx = x;
        for ch in text.chars() {
            for (r, row) in glyph(ch).iter().enumerate() {
                for (c, b) in row.bytes().enumerate() {
                    if b == b'#' {
                        self.put_pixel(cx + c as i32, y + r as i32, rgb);
                    }
                }
            }
            cx += glyph_advance(ch) as i32;
        }
    }

    pub fn draw_text_centered(&mut self, y: i32, text: &str, rgb: Rgb) {
        let x = VIEW_X + (SCREEN_WIDTH as i32 - glyph_run(text) + 3) / 2;
        self.draw_text(x, y, text, rgb);
    }
}

fn glyph_run(text: &str) -> i32 {
    text.chars().map(|c| glyph_advance(c) as i32).sum()
}
