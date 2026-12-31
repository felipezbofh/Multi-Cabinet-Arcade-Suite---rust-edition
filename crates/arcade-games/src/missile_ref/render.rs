//! Drawing: a 256x231 picture in the arcade's flat colours.

use super::*;
use super::super::assets::{
    glyph_rows, WaveColors, BLAST_COLORS, BOMBER_SPRITE, CITY_RUIN, CITY_SPRITE, COL_BLUE,
    COL_CYAN, COL_MAGENTA, COL_RED, COL_WHITE, COL_YELLOW, GROUND_PROFILE, MISSILE_SPRITE,
    SATELLITE_SPRITE, WAVE_SCHEMES,
};

const W: i32 = WIDTH as i32;

/// Height of the ground surface at `x`.
fn ground_y(x: i32) -> i32 {
    let x = x.clamp(0, W - 1);
    let i = GROUND_PROFILE.iter().position(|p| p.0 >= x).unwrap_or(0).max(1);
    let ((x0, y0), (x1, y1)) = (GROUND_PROFILE[i - 1], GROUND_PROFILE[i]);
    y0 + ((y1 - y0) * (x - x0) + (x1 - x0) / 2) / (x1 - x0).max(1)
}

/// Is (`dx`, `dy`) inside the eight-sided blast of radius `r`?
fn in_octagon(dx: i32, dy: i32, r: f32) -> bool {
    let (a, b) = (dx.abs() as f32, dy.abs() as f32);
    a.max(b) + 0.414 * a.min(b) <= r + 0.5
}

impl MissileGame {
    fn scheme(&self) -> WaveColors {
        // The attract screens always wear the first set.
        let wave = if self.state == GameState::Attract { 1 } else { self.active().wave };
        WAVE_SCHEMES[((wave.saturating_sub(1)) / 2) as usize % WAVE_SCHEMES.len()]
    }

    fn put_px(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x >= 0 && x < W && y >= 0 && y < HEIGHT as i32 {
            let i = (y as usize * WIDTH + x as usize) * 4;
            self.framebuffer[i..i + 3].copy_from_slice(&rgb);
            self.framebuffer[i + 3] = 255;
        }
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: [u8; 3]) {
        for py in y..y + h {
            for px in x..x + w {
                self.put_px(px, py, rgb);
            }
        }
    }

    fn draw_line(&mut self, from: (f32, f32), to: (f32, f32), rgb: [u8; 3]) {
        let (mut x, mut y, x1, y1) = (from.0 as i32, from.1 as i32, to.0 as i32, to.1 as i32);
        let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
        let (sx, sy) = (if x < x1 { 1 } else { -1 }, if y < y1 { 1 } else { -1 });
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

    fn draw_blast(&mut self, x: f32, y: f32, radius: f32, rgb: [u8; 3]) {
        let (cx, cy, n) = (x as i32, y as i32, radius as i32 + 1);
        for dy in -n..=n {
            for dx in -n..=n {
                if in_octagon(dx, dy, radius) {
                    self.put_px(cx + dx, cy + dy, rgb);
                }
            }
        }
    }

    fn draw_sprite<const N: usize>(&mut self, x: i32, y: i32, art: &[[u8; N]], flip: bool, colors: [[u8; 3]; 2]) {
        for (ry, row) in art.iter().enumerate() {
            for cx in 0..N {
                let v = row[if flip { N - 1 - cx } else { cx }];
                if v != 0 {
                    self.put_px(x + cx as i32, y + ry as i32, colors[(v - 1) as usize]);
                }
            }
        }
    }

    /// Text in 8x8 cells, each glyph pixel `sx` by `sy`.
    fn draw_scaled(&mut self, x: i32, y: i32, text: &str, sx: i32, sy: i32, rgb: [u8; 3]) {
        for (i, ch) in text.chars().enumerate() {
            for (ry, bits) in glyph_rows(ch).iter().enumerate() {
                for cx in 0..7 {
                    if bits & (0x40 >> cx) != 0 {
                        self.fill_rect(x + (i as i32 * 8 + cx) * sx, y + ry as i32 * sy, sx, sy, rgb);
                    }
                }
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, rgb: [u8; 3]) {
        self.draw_scaled(x, y, text, 1, 1, rgb);
    }

    fn draw_text_centered(&mut self, y: i32, text: &str, rgb: [u8; 3]) {
        self.draw_text((W - text.chars().count() as i32 * 8) / 2, y, text, rgb);
    }

    fn blast_color(&self, offset: usize) -> [u8; 3] {
        BLAST_COLORS[((self.frame_count / 2) as usize + offset) % BLAST_COLORS.len()]
    }

    fn clear(&mut self, rgb: [u8; 3]) {
        for px in self.framebuffer.chunks_exact_mut(4) {
            px.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }

    pub(super) fn render(&mut self) {
        match self.state {
            GameState::Attract => self.render_attract(),
            GameState::TheEnd => self.render_the_end(),
            _ => self.render_game(),
        }
    }

    fn render_game(&mut self) {
        let sc = self.scheme();
        self.clear(sc.sky);
        self.render_hud();
        self.render_ground();
        self.render_trails_and_aircraft();
        self.render_blasts();
        match self.state {
            GameState::WaveIntro => {
                let player = (self.active_player + 1).to_string();
                self.draw_text(88, 80, "PLAYER", sc.main);
                self.draw_text(144, 80, &player, sc.enemy);
                self.draw_text(80, 111, &wave_multiplier(self.active().wave).to_string(), sc.enemy);
                self.draw_text(96, 111, "X POINTS", sc.main);
                self.draw_text(50, 165, "DEFEND", sc.main);
                self.draw_text(150, 165, "CITIES", sc.main);
                self.render_crosshair();
            }
            GameState::Playing => self.render_crosshair(),
            GameState::WaveTally => self.render_tally(),
            GameState::HighScoreEntry => self.render_high_score_entry(),
            _ => {}
        }
    }

    fn render_hud(&mut self) {
        let sc = self.scheme();
        let scores = [(0, 70), (1, 214)];
        for (player, right) in scores {
            if player == 0 || self.num_players == 2 {
                let text = self.players[player].score.to_string();
                self.draw_text(right - text.len() as i32 * 8, 1, &text, sc.enemy);
                // An arrow points at whoever is playing.
                if self.state != GameState::Attract && player == self.active_player {
                    for (dy, (from, len)) in [(3, 2), (2, 3), (1, 7), (0, 8), (1, 7), (2, 3), (3, 2)].into_iter().enumerate() {
                        self.fill_rect(right + 1 + from, 1 + dy as i32, len.min(8 - from), 1, sc.main);
                    }
                }
            }
        }
        let high = self.high_score.to_string();
        self.draw_text(139 - high.len() as i32 * 8, 1, &high, sc.enemy);
    }

    fn render_ground(&mut self) {
        let sc = self.scheme();
        for x in 0..W {
            let top = ground_y(x);
            self.fill_rect(x, top, 1, HEIGHT as i32 - top, sc.ground);
        }

        let cities = self.players[self.active_player].cities;
        for (i, &cx) in CITY_XS.iter().enumerate() {
            let x = cx as i32;
            let base = ground_y(x) + 2;
            if cities[i] {
                self.draw_sprite(x - 8, base - CITY_SPRITE.len() as i32, &CITY_SPRITE, false, [sc.main, sc.accent]);
            } else {
                self.draw_sprite(x - 8, base - CITY_RUIN.len() as i32 - 1, &CITY_RUIN, false, [sc.ground; 2]);
            }
        }

        // Ten missiles to a base, stacked one, two, three and four.
        let bases = self.players[self.active_player].bases.clone();
        for b in &bases {
            let bx = b.x as i32;
            if !b.alive {
                self.fill_rect(bx - 3, BASE_TOP_Y as i32 + 2, 6, 4, sc.sky);
            }
            let mut drawn = 0;
            for row in 0..4 {
                for col in 0..=row {
                    if drawn < b.ammo {
                        let x = bx - row * 3 + col * 6 - 1;
                        self.draw_sprite(x, LAUNCH_Y as i32 + row * 3, &MISSILE_SPRITE, false, [sc.main; 2]);
                        drawn += 1;
                    }
                }
            }
            if self.state == GameState::Playing {
                let x = bx.clamp(12, W - 12) - 12;
                if b.ammo == 0 {
                    self.draw_text(x, 222, "OUT", sc.main);
                } else if b.ammo <= 3 {
                    self.draw_text(x, 222, "LOW", sc.main);
                }
            }
        }
    }

    fn render_trails_and_aircraft(&mut self) {
        let sc = self.scheme();
        let head = self.blast_color(0);

        for (i, m) in self.friendly_missiles.clone().iter().enumerate() {
            self.draw_line((m.start_x, m.start_y), (m.x, m.y), sc.main);
            self.put_px(m.x as i32, m.y as i32, head);
            // A flashing X marks where it will burst.
            let (tx, ty, col) = (m.target_x as i32, m.target_y as i32, self.blast_color(i));
            for d in -2..=2 {
                self.put_px(tx + d, ty + d, col);
                self.put_px(tx + d, ty - d, col);
            }
        }

        for m in &self.enemy_missiles.clone() {
            self.draw_line((m.start_x, m.start_y), (m.x, m.y), sc.enemy);
            let (mx, my) = (m.x as i32, m.y as i32);
            if m.kind == EnemyKind::SmartBomb {
                for (dx, dy) in [(0, -2), (-1, -1), (1, -1), (-2, 0), (2, 0), (-1, 1), (1, 1), (0, 2)] {
                    self.put_px(mx + dx, my + dy, head);
                }
                self.put_px(mx, my, sc.enemy);
            } else {
                self.put_px(mx, my, head);
            }
        }

        for ac in &self.aircraft.clone() {
            let (ax, ay) = (ac.x as i32, ac.y as i32);
            match ac.kind {
                AircraftKind::Bomber => self.draw_sprite(ax - 7, ay - 5, &BOMBER_SPRITE, ac.vx < 0.0, [sc.enemy; 2]),
                AircraftKind::Satellite => self.draw_sprite(ax - 6, ay - 6, &SATELLITE_SPRITE, false, [sc.enemy, sc.main]),
            }
        }
    }

    fn render_blasts(&mut self) {
        let color = self.blast_color(0);
        for ex in &self.explosions.clone() {
            self.draw_blast(ex.x, ex.y, blast_radius(ex), color);
        }
    }

    fn render_crosshair(&mut self) {
        let sc = self.scheme();
        let (cx, cy) = (self.cursor_x as i32, self.cursor_y as i32);
        self.fill_rect(cx - 3, cy, 7, 1, sc.main);
        self.fill_rect(cx, cy - 3, 1, 7, sc.main);
    }

    fn render_tally(&mut self) {
        let sc = self.scheme();
        let mult = wave_multiplier(self.active().wave);
        self.draw_text_centered(68, "BONUS POINTS", sc.main);
        if self.tally_missiles_done > 0 {
            let points = (self.tally_missiles_done * 5 * mult).to_string();
            self.draw_text(116 - points.len() as i32 * 8, 106, &points, sc.enemy);
            for i in 0..self.tally_missiles_done as i32 {
                self.draw_sprite(122 + i * 4, 108, &MISSILE_SPRITE, false, [sc.main; 2]);
            }
        }
        if self.tally_cities_done > 0 {
            let points = (self.tally_cities_done * 100 * mult).to_string();
            self.draw_text(108 - points.len() as i32 * 8, 131, &points, sc.enemy);
            for i in 0..self.tally_cities_done as i32 {
                self.draw_sprite(120 + i * 17, 130, &CITY_SPRITE, false, [sc.main, sc.enemy]);
            }
        }
    }

    /// A blast fills the screen, with the words cut out of it.
    fn render_the_end(&mut self) {
        let sc = self.scheme();
        self.clear(sc.enemy);
        let t = THE_END_FRAMES.saturating_sub(self.state_timer) as f32;
        let left = self.state_timer as f32;
        let radius = (t * 0.6).min(left * 0.9).min(84.0);
        self.draw_blast(128.0, 112.0, radius, self.blast_color(0));
        // Letters three pixels wide and ten tall a dot, seen only inside the blast.
        for (i, ch) in "THE END".chars().enumerate() {
            for (ry, bits) in glyph_rows(ch).iter().enumerate() {
                for cx in 0..7 {
                    if bits & (0x40 >> cx) == 0 {
                        continue;
                    }
                    for py in 0..10 {
                        for px in 0..3 {
                            let x = 44 + i as i32 * 24 + cx * 3 + px;
                            let y = 77 + ry as i32 * 10 + py;
                            if in_octagon(x - 128, y - 112, radius) {
                                self.put_px(x, y, sc.enemy);
                            }
                        }
                    }
                }
            }
        }
        let score = self.active().score.to_string();
        self.draw_text(70 - score.len() as i32 * 8, 1, &score, self.blast_color(0));
    }

    /// The message crawling along the ground.
    fn render_ground_message(&mut self) {
        let text = if self.free_play {
            "GAME OVER    PRESS 1P OR 2P START    FREE PLAY    "
        } else if self.credits == 0 {
            "GAME OVER    INSERT COINS    1 COIN 1 PLAY    "
        } else {
            "GAME OVER    PRESS 1P OR 2P START    "
        };
        let width = text.len() as i32 * 8;
        let shift = (self.frame_count / 2) as i32 % (width + W);
        let sky = self.scheme().sky;
        self.draw_text(W - shift, 220, text, sky);
    }

    fn render_attract(&mut self) {
        let phase = self.attract_timer;
        let sc = self.scheme();
        self.clear(sc.sky);

        if phase < LOGO_FRAMES {
            let logo = [COL_BLUE, COL_RED, COL_WHITE, COL_MAGENTA][self.attract_round as usize % 4];
            self.draw_scaled(28, 70, "MISSILE", 4, 4, logo);
            self.draw_scaled(28, 118, "COMMAND", 4, 4, logo);
            for (x, y) in self.logo_holes.clone() {
                self.draw_blast(x, y, 9.0, sc.sky);
            }
            let color = [COL_CYAN, COL_MAGENTA, COL_BLUE, COL_YELLOW][self.attract_round as usize % 4];
            for ex in &self.attract_logo_blasts.clone() {
                self.draw_blast(ex.x, ex.y, ex.radius.min(9.0), color);
            }
            return;
        }

        self.render_hud();
        self.render_ground();
        self.draw_text(50, 165, "DEFEND", sc.main);
        self.draw_text(150, 165, "CITIES", sc.main);
        if phase < DEMO_END {
            self.render_trails_and_aircraft();
            self.render_blasts();
            self.render_crosshair();
        } else {
            self.draw_text_centered(24, "HIGH SCORES", sc.main);
            for (i, e) in self.high_scores.clone().iter().take(8).enumerate() {
                let y = 40 + i as i32 * 10;
                let initials: String = e.initials.iter().collect();
                self.draw_text(80, y, &initials, sc.enemy);
                let score = e.score.to_string();
                self.draw_text(184 - score.len() as i32 * 8, y, &score, sc.enemy);
            }
            self.draw_text(12, 134, "BONUS CITY EVERY", sc.main);
            self.draw_text(148, 134, "10000", sc.enemy);
            self.draw_text(196, 134, "POINTS", sc.main);
        }
        // Red arrows drop onto the cities.
        if (phase / 16) % 4 != 3 {
            for &cx in &CITY_XS {
                let x = cx as i32;
                self.fill_rect(x - 1, 183, 3, 4, sc.enemy);
                for (i, half) in [3, 2, 1, 0].into_iter().enumerate() {
                    self.fill_rect(x - half, 187 + i as i32, half * 2 + 1, 1, sc.enemy);
                }
            }
        }
        self.render_ground_message();
    }

    fn render_high_score_entry(&mut self) {
        let sc = self.scheme();
        self.draw_text_centered(64, "GREAT SCORE", sc.enemy);
        self.draw_text_centered(84, "ENTER YOUR INITIALS", sc.main);
        for i in 0..3 {
            let x = 108 + i as i32 * 16;
            let ch = self.hs_initials[i].to_string();
            self.draw_text(x, 112, &ch, sc.enemy);
            if i == self.hs_cursor && (self.frame_count / 10) % 2 == 0 {
                self.fill_rect(x, 121, 7, 2, sc.main);
            }
        }
        self.draw_text_centered(140, "FIRE TO SELECT", sc.main);
    }
}
