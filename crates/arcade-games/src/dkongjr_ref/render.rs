//! Software renderer: the 224x256 playfield drawn at [`RENDER_SCALE`] times the detail.

use super::assets::*;
use super::game::*;
use super::junior::Pose;
use super::upscale::{upscaled, upscaled_glyph, Upscaled};
use super::stages::{PlatStyle, VineStyle};

/// How a sprite is placed: mirrored, with one colour swapped for another.
#[derive(Clone, Copy, Default)]
struct Look {
    flip: bool,
    swap: Option<(u8, u8)>,
}

fn flip(flip: bool) -> Look {
    Look { flip, swap: None }
}

impl DkongJrGame {
    /// Sets one pixel of the high-resolution picture.
    pub(crate) fn hput(&mut self, x: i32, y: i32, c: Rgb) {
        if (0..FRAME_WIDTH as i32).contains(&x) && (0..FRAME_HEIGHT as i32).contains(&y) {
            let i = (y as usize * FRAME_WIDTH + x as usize) * 4;
            self.framebuffer[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }

    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        self.rect(x, y, 1, 1, c);
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        let clip = |v: i32, max: usize| (v * RENDER_SCALE as i32).clamp(0, max as i32) as usize;
        let (x0, x1) = (clip(x, FRAME_WIDTH), clip(x + w, FRAME_WIDTH));
        for row in clip(y, FRAME_HEIGHT)..clip(y + h, FRAME_HEIGHT) {
            for px in self.framebuffer[(row * FRAME_WIDTH + x0) * 4..(row * FRAME_WIDTH + x1.max(x0)) * 4].chunks_exact_mut(4) {
                px.copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }

    /// Draws a code grid already enlarged to the picture's resolution.
    fn blit(&mut self, art: &Upscaled, x: i32, y: i32, look: Look) {
        let k = RENDER_SCALE as i32;
        for r in 0..art.h {
            for i in 0..art.w {
                let mut code = art.codes[r * art.w + i];
                if let Some((from, to)) = look.swap {
                    if from == code {
                        code = to;
                    }
                }
                if let Some(c) = color(code) {
                    let i = if look.flip { art.w - 1 - i } else { i };
                    self.hput(x * k + i as i32, y * k + r as i32, c);
                }
            }
        }
    }

    fn sprite(&mut self, s: Sprite, x: i32, y: i32, look: Look) {
        self.blit(&upscaled(s), x, y, look);
    }

    /// Text in the 8-pixel cell grid; `scale` enlarges each pixel.
    fn text_scaled(&mut self, s: &str, x: i32, y: i32, c: Rgb, scale: i32) {
        let k = RENDER_SCALE as i32;
        for (n, ch) in s.chars().enumerate() {
            let art = upscaled_glyph(ch);
            let left = (x + n as i32 * 8 * scale) * k;
            for r in 0..art.h as i32 * scale {
                for i in 0..art.w as i32 * scale {
                    if art.codes[(r / scale) as usize * art.w + (i / scale) as usize] == b'X' {
                        self.hput(left + i, y * k + r, c);
                    }
                }
            }
        }
    }

    fn text(&mut self, s: &str, x: i32, y: i32, c: Rgb) {
        self.text_scaled(s, x, y, c, 1);
    }

    fn text_centered(&mut self, s: &str, y: i32, c: Rgb) {
        self.text(s, (SCREEN_WIDTH as i32 - s.len() as i32 * 8) / 2, y, c);
    }

    pub(crate) fn render(&mut self) {
        self.framebuffer.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[0, 0, 0, 255]));
        match self.mode {
            GameMode::Attract => match self.attract_page() {
                AttractPage::Scores => self.draw_scores(),
                AttractPage::Demo => self.draw_stage(),
                AttractPage::Title => self.draw_title(),
            },
            GameMode::IntroCage => self.draw_intro(self.state_timer as i32),
            GameMode::Playing | GameMode::PlayerDeath | GameMode::StageClear | GameMode::VictoryRescue => {
                self.draw_stage()
            }
            GameMode::HighScoreEntry => self.draw_entry(),
            GameMode::GameOver => {
                self.draw_stage();
                self.rect(56, 116, 112, 16, BLACK);
                self.text_centered("GAME  OVER", 120, RED);
            }
        }
        self.draw_scoreline();
    }

    fn draw_scoreline(&mut self) {
        self.text("1UP", 24, 0, RED);
        self.text("HIGH SCORE", 72, 0, RED);
        let one = format!("{:06}", self.players[0].score);
        let top = format!("{:06}", self.high_score);
        self.text(&one, 8, 8, WHITE);
        self.text(&top, 88, 8, WHITE);
        if self.two_player {
            self.text("2UP", 184, 0, RED);
            let two = format!("{:06}", self.players[1].score);
            self.text(&two, 168, 8, WHITE);
        }
    }

    /// Spare lives and the bonus / level box.
    fn draw_status(&mut self) {
        let p = *self.cur_player();
        for i in 0..i32::from(p.lives.saturating_sub(1).min(4)) {
            self.junior_head(180.0 + i as f32 * 8.0, 21.5);
        }
        for (x, w) in [(153, 44), (198, 15)] {
            self.rect(x, 28, w, 20, WHITE);
            self.rect(x + 1, 29, w - 2, 19, BLACK);
            self.rect(x + 2, 30, w - 4, 11, LILAC);
            self.rect(x + 3, 31, w - 6, 9, BLACK);
        }
        let bonus = format!("{:04}", self.bonus);
        self.text(&bonus, 163, 32, WHITE);
        // The plus-shaped mark ahead of the figure.
        self.rect(157, 35, 5, 1, LILAC);
        self.rect(159, 33, 1, 5, LILAC);
        self.text(&p.level.min(9).to_string(), 202, 32, WHITE);
        for (i, ch) in "BONUS".chars().enumerate() {
            self.text(&ch.to_string(), 157 + i as i32 * 7, 42, LILAC);
        }
        self.text("L", 201, 42, LILAC);
    }

    fn draw_water(&mut self) {
        for x in (0..SCREEN_WIDTH as i32).step_by(8) {
            self.sprite(WATER, x, 248, flip(false));
        }
    }

    fn draw_girder(&mut self, x0: i32, x1: i32, y: i32) {
        for x in (x0..x1).step_by(8) {
            self.sprite(GIRDER, x, y, flip(false));
        }
    }

    /// Grass cap on an earth trunk that runs down into the water.
    fn draw_island(&mut self, x0: i32, x1: i32, y: i32) {
        for ty in (y + 8..SCREEN_HEIGHT as i32).step_by(8) {
            for x in (x0 + 8..x1 - 8).step_by(8) {
                self.sprite(TRUNK, x, ty, flip(false));
            }
        }
        for x in (x0 + 8..x1 - 8).step_by(8) {
            self.sprite(GRASS, x, y, flip(false));
        }
        self.sprite(GRASS_END, x0, y, flip(false));
        self.sprite(GRASS_END, x1 - 8, y, flip(true));
    }

    fn draw_pipe(&mut self, x0: i32, x1: i32, y: i32) {
        // Rows of the tube from the outside in, as (inset, colour).
        for (inset, c) in [(0, PINK_PIPE), (1, WHITE), (3, PINK_PIPE), (5, BLACK)] {
            let (l, r, t, b) = (x0 + inset, x1 - inset, y + inset, y + 16 - inset);
            self.rect(l, t, r - l, b - t, c);
            let round: &[(i32, i32)] = if inset == 0 { &[(0, 0), (1, 0), (2, 0), (0, 1), (0, 2), (1, 1)] } else { &[(0, 0)] };
            let outside = match inset {
                0 => BLACK,
                1 => PINK_PIPE,
                _ => WHITE,
            };
            for &(dx, dy) in round {
                for (cx, cy) in [(l + dx, t + dy), (r - 1 - dx, t + dy), (l + dx, b - 1 - dy), (r - 1 - dx, b - 1 - dy)] {
                    self.put(cx, cy, outside);
                }
            }
        }
    }

    /// The white insulator where a wire leaves a tube.
    fn draw_insulator(&mut self, x: i32, y: i32) {
        self.rect(x, y, 2, 6, WHITE);
        self.rect(x + 2, y + 2, 2, 2, WHITE);
        self.rect(x + 4, y + 1, 2, 4, LILAC);
    }

    fn draw_vine(&mut self, x: i32, y0: i32, y1: i32, style: VineStyle) {
        match style {
            VineStyle::Vine => {
                for y in y0..y1 - 2 {
                    self.put(x - 1, y, PINK);
                    self.put(x, y, PINK);
                    self.put(x + 1, y, ORANGE);
                }
                // A tuft of leaves at the tip and now and then along the stem.
                for y in (y0 + 56..y1 - 32).step_by(64).chain([y1 - 3]) {
                    self.sprite(LEAF_L, x - 4, y, flip(false));
                    self.sprite(LEAF_L, x + 2, y - 1, flip(true));
                }
            }
            VineStyle::RopeChain | VineStyle::BlueChain => {
                let c = if style == VineStyle::RopeChain { ORANGE } else { BLUE };
                for y in y0..y1 - 3 {
                    // Interlocking links, two pixels at a time.
                    let off = if (y - y0) / 2 % 2 == 0 { -2 } else { 0 };
                    self.rect(x + off, y, 2, 1, c);
                }
                self.rect(x - 2, y1 - 3, 4, 1, c);
                self.rect(x - 4, y1 - 2, 8, 1, c);
                self.rect(x - 2, y1 - 1, 4, 1, c);
                self.rect(x - 1, y1 - 2, 2, 1, YELLOW);
            }
            VineStyle::GreenRope => {
                self.rect(x - 1, y0, 2, y1 - y0 - 3, GREEN);
                self.rect(x - 3, y1 - 3, 2, 3, GREEN);
                self.rect(x + 1, y1 - 3, 2, 3, GREEN);
            }
            VineStyle::Pole => {
                for (dx, c) in [(-3, LILAC), (-2, WHITE), (-1, LILAC)] {
                    self.rect(x + dx, y0, 1, y1 - y0, c);
                }
            }
        }
    }

    /// A chain-link rail at the side of the chains stage.
    fn draw_rail(&mut self, x: i32, y0: i32, y1: i32) {
        for y in (y0..y1).step_by(8) {
            self.rect(x - 2, y, 4, 1, BLUE);
            self.rect(x - 4, y + 1, 2, 5, BLUE);
            self.rect(x + 2, y + 1, 2, 5, BLUE);
            self.rect(x - 2, y + 6, 4, 1, BLUE);
            self.rect(x - 1, y + 3, 2, 1, YELLOW);
            self.rect(x - 1, y + 7, 2, 1, BLUE);
        }
    }

    fn draw_scenery(&mut self) {
        if matches!(self.stage, StageKind::Vines1 | StageKind::Springboard2) {
            self.draw_water();
        }
        for v in self.vines.clone() {
            let (x, y0, y1) = (v.x as i32, v.y_top as i32, v.y_bot as i32);
            if self.stage == StageKind::Chains4 && v.style == VineStyle::Pole {
                self.draw_rail(x, y0, y1);
            } else {
                self.draw_vine(x, y0, y1, v.style);
            }
        }
        for p in self.platforms.clone() {
            let (x0, x1, y) = (p.x0 as i32, p.x1 as i32, p.y as i32);
            match p.style {
                PlatStyle::Girder => self.draw_girder(x0, x1, y),
                PlatStyle::Island => self.draw_island(x0, x1, y),
                PlatStyle::Pipe => self.draw_pipe(x0, x1, y),
                PlatStyle::Floor if self.stage == StageKind::Hideout3 => self.draw_pipe(x0, x1, y),
                PlatStyle::Floor => self.draw_lattice(x0, x1, y, 8),
                PlatStyle::Beam => self.draw_lattice(x0, x1, y, 16),
            }
        }
        match self.stage {
            // The rope that carries the hanging pieces.
            StageKind::Springboard2 => {
                self.rect(40, 152, 176, 2, ORANGE);
                for x in [76, 124] {
                    self.rect(x - 2, 154, 5, 1, GREEN);
                }
            }
            StageKind::Hideout3 => self.draw_wiring(),
            _ => {}
        }
    }

    fn draw_lattice(&mut self, x0: i32, x1: i32, y: i32, h: i32) {
        for x in (x0..x1).step_by(8) {
            self.rect(x, y, 8, 1, CYAN);
            self.rect(x, y + 1, 8, 1, BLUE);
            self.rect(x, y + 2, 8, 1, CYAN);
            self.rect(x + 1, y + 3, 2, h - 6, CYAN);
            self.rect(x + 3, y + 3, 1, h - 6, BLUE);
            self.rect(x, y + h - 3, 8, 1, CYAN);
            self.rect(x, y + h - 2, 8, 1, BLUE);
            self.rect(x, y + h - 1, 8, 1, CYAN);
        }
    }

    /// Zig-zag live wires under the long tubes, their insulators and the drips.
    fn draw_wiring(&mut self) {
        for p in self.platforms.clone() {
            if p.style != PlatStyle::Pipe || p.x1 - p.x0 <= 40.0 {
                continue;
            }
            let (x0, x1, y) = (p.x0 as i32, p.x1 as i32, p.y as i32);
            // The top tube has Mario's coil instead of a long wire.
            let wired = if y > 80 { x0 + 14..x1 - 14 } else { 0..0 };
            for x in wired {
                let z = (x % 8 - 4).abs();
                self.put(x, y + 17 + z, LILAC);
            }
            self.draw_insulator(x0 + 8, y + 16);
            self.draw_insulator(x1 - 14, y + 16);
            for dx in [12, 44, 92, 124] {
                for (i, gap) in [26, 32, 39].iter().enumerate() {
                    self.rect(x0 + dx + i as i32 % 2 * 2, y + gap, 1, 2, LILAC);
                }
            }
        }
        // Mario's winch above the upper tube.
        self.draw_pipe(56, 88, 66);
        for x in 62..82 {
            self.put(x, 73 + (x % 4 - 2).abs(), WHITE);
        }
        self.draw_insulator(56, 72);
        self.draw_insulator(82, 72);
    }

    fn draw_stage(&mut self) {
        self.draw_scenery();
        self.draw_status();
        for m in self.moving_plats.clone() {
            let (x0, x1, y) = (m.x as i32, (m.x + m.w) as i32, m.y as i32);
            self.rect(x0 + 1, y, x1 - x0 - 2, 5, GREEN);
            for x in (x0 + 2..x1 - 1).step_by(4) {
                self.rect(x, y + 5, 2, 2, GREEN);
            }
        }
        if let Some((x, y)) = self.spring {
            self.springboard(x, y + 8.0, self.spring_anim > 0);
        }

        for k in self.chain_keys.clone() {
            let x = k.x as i32;
            // Post and padlock on the beam, then the key somewhere on its chain.
            self.post_cap(k.x, 62.0);
            self.rect(x - 2, 66, 3, 10, BLUE);
            self.padlock(k.x, 83.0, k.locked);
            if !k.locked {
                self.key_shield(k.x, k.y, false);
            }
        }

        let (cx, cy) = (self.cage_x as i32, self.cage_y as i32);
        if self.stage == StageKind::Chains4 {
            // Guy ropes from the cage down to the posts on the beam.
            for i in 0..52 {
                self.put(cx - i, cy + 16 + i / 2, BLUE);
                self.put(cx + 47 + i, cy + 16 + i / 2, BLUE);
            }
        }
        self.cage(cx as f32, cy as f32, self.frame_count as u32);

        let whip = self.mario_whip_timer > 0 && (self.mario_whip_timer / 6) % 2 == 0;
        self.mario(self.mario_x, self.mario_y, 1.0, whip);

        if let Some((x, y)) = self.key {
            let pink = (self.frame_count / 12) % 2 == 1;
            self.key_shield(x, y, pink);
        }
        for f in self.fruits.clone() {
            if f.state < 2 {
                self.fruit(f.x, f.y + 1.0, f.kind);
            }
        }
        for e in self.enemies.clone() {
            let dir = if e.vx < 0.0 { -1.0 } else { 1.0 };
            let t = e.anim as f32;
            match e.kind {
                EnemyKind::RedSnapjaw | EnemyKind::BlueSnapjaw => {
                    let blue = e.kind == EnemyKind::BlueSnapjaw;
                    if e.on_vine {
                        // Climbing back up shows the head uppermost.
                        self.snapjaw_climbing(e.x, e.y, e.vy < 0.0, blue, t);
                    } else {
                        self.snapjaw_walking(e.x, e.y, dir, blue, t);
                    }
                }
                EnemyKind::Nitpicker => self.bird(e.x, e.y, dir, t),
                EnemyKind::Egg => self.egg(e.x, e.y),
                EnemyKind::SparkRed => self.spark(e.x, e.y - 6.0, true, t),
                EnemyKind::SparkBlue => self.spark(e.x, e.y - 4.0, false, t),
            }
        }
        self.draw_junior();
        for p in self.popups.clone() {
            let s = p.points.to_string();
            self.text(&s, p.x as i32 - s.len() as i32 * 4, p.y as i32, WHITE);
        }
    }

    fn draw_junior(&mut self) {
        let jr = self.jr;
        let dir = if jr.facing_right { 1.0 } else { -1.0 };
        if !jr.alive {
            let up = (self.state_timer / 10) % 2 == 1;
            self.junior(jr.x, jr.y.min(248.0), 1.0, Pose::Dead(up));
        } else if jr.on_vine {
            // Hands and feet move with the distance travelled, so they rest when Junior does.
            let phase = (jr.y + jr.x) * std::f32::consts::TAU / 14.0;
            if jr.two_vines {
                let near = |side: f32| {
                    self.vines
                        .iter()
                        .map(|v| v.x - jr.x)
                        .filter(|d| d * side > 0.0 && d.abs() <= 34.0)
                        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                        .unwrap_or(side * 8.0)
                };
                let (left, right) = (near(-1.0), near(1.0));
                self.junior(jr.x, jr.y, 1.0, Pose::Straddle { left, right, phase });
            } else {
                let near = self.vines.iter().map(|v| v.x).find(|v| (v - jr.x).abs() <= 9.0);
                let reach = near.map_or(dir * 8.0, |v| v - jr.x);
                self.junior(jr.x, jr.y, if reach >= 0.0 { 1.0 } else { -1.0 }, Pose::Climb { reach: reach.abs().max(3.0), phase });
            }
        } else if !jr.on_ground {
            self.junior(jr.x, jr.y, dir, Pose::Jump);
        } else if jr.vx == 0.0 {
            self.junior(jr.x, jr.y, 1.0, Pose::Sit);
        } else {
            self.junior(jr.x, jr.y, dir, Pose::Walk(jr.x * std::f32::consts::TAU / 14.0));
        }
    }

    fn draw_scores(&mut self) {
        self.text_centered(if self.free_play { "FREE PLAY" } else { "INSERT COIN" }, 56, LILAC);
        self.text("PLAYER", 56, 80, YELLOW);
        self.text("COIN", 136, 80, YELLOW);
        for n in 1..=2 {
            let y = 80 + n * 16;
            self.text(&n.to_string(), 72, y, LILAC);
            self.text(&if self.free_play { 0 } else { n }.to_string(), 144, y, LILAC);
        }
        for (s, x) in [("RANK", 8), ("SCORE", 56), ("NAME", 144)] {
            self.text(s, x, 144, LILAC);
        }
        for (i, (rank, hs)) in ["1ST", "2ND", "3RD", "4TH", "5TH"].iter().zip(self.high_scores.clone()).enumerate() {
            let y = 160 + i as i32 * 16;
            let c = [ORANGE, ORANGE, YELLOW, YELLOW, WHITE][i];
            self.text(rank, 8, y, c);
            self.text(&format!("{:06}", hs.score), 56, y, c);
            self.text(std::str::from_utf8(&hs.initials).unwrap_or("AAA"), 144, y, c);
        }
        let credit = format!("CREDIT {:02}", self.credits);
        self.text(&credit, 136, 248, GREEN);
    }

    /// Title lettering stretched to `w` x `h`, with a blue outline and blue stars.
    fn logo(&mut self, art: Sprite, y: i32, w: i32, h: i32, face: Rgb) {
        let k = RENDER_SCALE as i32;
        let big = upscaled(art);
        let (x, y, w, h) = ((SCREEN_WIDTH as i32 - w) / 2 * k, y * k, w * k, h * k);
        let code = |dx: i32, dy: i32| big.codes[(dy * big.h as i32 / h) as usize * big.w + (dx * big.w as i32 / w) as usize];
        for pass in 0..3 {
            for dy in 0..h {
                for dx in 0..w {
                    let (px, py) = (x + dx, y + dy);
                    match (pass, code(dx, dy)) {
                        // Only edge pixels need to cast an outline.
                        (0, b'X' | b's')
                            if dx == 0 || dy == 0 || dx == w - 1 || dy == h - 1
                                || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| code(dx + a, dy + b) == b'.') =>
                        {
                            for oy in -7..=7 {
                                for ox in -7..=7 {
                                    if ox * ox + oy * oy <= 52 {
                                        self.hput(px + ox, py + oy, BLUE);
                                    }
                                }
                            }
                        }
                        (1, b'X') => self.hput(px, py, face),
                        (2, b's') => self.hput(px, py, BLUE),
                        _ => {}
                    }
                }
            }
        }
    }

    fn draw_title(&mut self) {
        self.logo(LOGO_TOP, 82, 144, 19, SKY);
        self.logo(LOGO_BOTTOM, 106, 148, 34, [243, 187, 23]);
        self.text("TM", 188, 98, SKY);
        self.mario(40.0, 77.0, 1.0, false);
        // Junior swinging on a vine under the logo.
        let sway = [0, 1, 2, 1][(self.frame_count / 20) as usize % 4] - 1;
        self.rect(152 + sway, 142, 2, 34, GREEN);
        self.junior((146 + sway) as f32, 186.0, 1.0, Pose::Climb { reach: 7.0, phase: 1.2 });
        self.text_centered(if self.free_play { "PRESS START" } else { "INSERT COIN" }, 232, SKY);
    }

    /// Two Marios haul the cage up, then push it to the far left.
    fn draw_intro(&mut self, t: i32) {
        self.draw_water();
        self.draw_girder(0, 192, 72);
        if t < 324 {
            let cage_y = 198 - (t * 158) / 324;
            for x in [91, 131] {
                self.rect(x, 24, 2, (cage_y - 24).max(0), GREEN);
                self.pulley(x as f32 + 1.0, 22.5);
            }
            self.cage(88.0, cage_y as f32, t as u32);
            self.mario(76.0, 72.0, 1.0, (t / 10) % 2 == 1);
            self.mario(148.0, 72.0, -1.0, (t / 10) % 2 == 1);
        } else {
            let cage_x = (88 - (t - 324) * 84 / 266).max(4);
            self.cage(cage_x as f32, 39.0, t as u32);
            let step = usize::from(cage_x > 4 && (t / 8) % 2 == 1);
            if cage_x > 4 {
                self.mario((cage_x - 8) as f32, 72.0, 1.0, step == 1);
            }
            self.mario((cage_x + 56) as f32, 72.0, -1.0, step == 1);
            self.text("GET", 16, 128, WHITE);
            self.key_shield(54.0, 131.0, false);
            self.text("KEY FROM", 64, 128, WHITE);
            self.mario(140.0, 138.0, 1.0, false);
            self.text("MARIO.", 152, 128, WHITE);
            self.text_centered("SAVE YOUR PAPA !", 144, WHITE);
            self.junior(112.0, 208.0, 1.0, Pose::Sit);
        }
    }

    fn draw_entry(&mut self) {
        self.text_centered("NEW HIGH SCORE!", 64, YELLOW);
        self.text_centered("ENTER INITIALS", 92, CYAN);
        for i in 0..3 {
            let blink = i == self.entry_cursor && (self.entry_blink / 12) % 2 == 0;
            let s = (self.entry_initials[i] as char).to_string();
            self.text(&s, 88 + i as i32 * 20, 128, if blink { YELLOW } else { WHITE });
        }
        self.text_centered("UP/DOWN LETTER", 170, GREEN);
        self.text_centered("JUMP TO CONFIRM", 188, GREEN);
    }
}
