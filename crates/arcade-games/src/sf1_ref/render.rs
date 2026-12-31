//! Every screen of the game.

use super::canvas::{mix, shade, Canvas, Rgb};
use super::game::{
    attack_window, ActionKind, BrawlGame, FighterState, GameMode, ProjectileKind, COUNTRY_NAMES, MAX_HP, ROUND_CARD_FRAMES,
    ROUND_FIGHT_CUE, STAGES, VS_FLAG_FRAMES,
};
use super::portraits;
use super::puppet::{self, Pose};
use super::roster::ROSTER;
use super::sprites;
use super::stages;

const WHITE: Rgb = [244, 244, 250];
const GOLD: Rgb = [250, 196, 48];
const RED: Rgb = [232, 56, 48];
const BLUE: Rgb = [132, 150, 250];

/// The pose a fighter is in this frame.
pub fn pose_for(f: &FighterState) -> Pose {
    use puppet::*;
    let elapsed = f32::from(f.action_total.saturating_sub(f.action_timer));
    let tick = f.anim_tick;
    // Wind up, hold the strike while the hit is live, then recover.
    let strike = |base: Pose, ready: Pose, hit: Pose| {
        let (from, to) = attack_window(f.action).unwrap_or((0, f.action_total));
        let (from, to, total) = (f32::from(from), f32::from(to), f32::from(f.action_total.max(1)));
        if elapsed < from {
            let t = elapsed / from.max(1.0);
            if t < 0.6 {
                lerp(base, ready, t / 0.6)
            } else {
                lerp(ready, hit, (t - 0.6) / 0.4)
            }
        } else if elapsed <= to {
            hit
        } else {
            lerp(hit, base, (elapsed - to) / (total - to).max(1.0))
        }
    };
    let cycle = |frames: &[Pose], each: u32| {
        let n = frames.len() as u32;
        let t = tick % (each * n);
        let i = (t / each) as usize;
        lerp(frames[i], frames[(i + 1) % n as usize], (t % each) as f32 / each as f32)
    };
    match f.action {
        // The stance bobs in five-frame steps.
        ActionKind::Idle => lerp(STANCE, BREATHE, [0.0, 0.4, 0.8, 1.0, 0.8, 0.4][(tick / 5 % 6) as usize]),
        ActionKind::WalkFwd => cycle(&[STEP_A, STEP_B, STANCE], 6),
        ActionKind::WalkBack => cycle(&[STANCE, STEP_B, STEP_A], 6),
        ActionKind::Crouch => CROUCH,
        ActionKind::Jump => {
            if !f.airborne() {
                PREJUMP
            } else if f.vx.abs() < 0.25 {
                if f.vy.abs() < 5.0 {
                    TUCK
                } else {
                    AIR
                }
            } else if f.vy.abs() < 7.0 {
                // Somersault over the top of a travelling jump.
                let spin = ((7.0 - f.vy) / 14.0).clamp(0.0, 1.0) * -4.0;
                Pose { turn: spin * if (f.vx > 0.0) == f.facing_right { 1.0 } else { -1.0 }, ..TUCK }
            } else {
                AIR
            }
        }
        ActionKind::BlockStand => BLOCK,
        ActionKind::BlockCrouch => BLOCK_LOW,
        ActionKind::PunchLight => strike(STANCE, JAB_READY, JAB),
        ActionKind::PunchMed => strike(STANCE, STRAIGHT_READY, STRAIGHT),
        ActionKind::PunchHeavy => strike(STANCE, HAYMAKER_READY, HAYMAKER),
        ActionKind::KickLight => strike(STANCE, SHIN_READY, SHIN),
        ActionKind::KickMed => strike(STANCE, ROUNDHOUSE_READY, MID_KICK),
        ActionKind::KickHeavy => strike(STANCE, ROUNDHOUSE_READY, HIGH_KICK),
        ActionKind::CrouchPunch => strike(CROUCH, CROUCH, LOW_PUNCH),
        ActionKind::CrouchKick => strike(CROUCH, SWEEP_READY, SWEEP),
        ActionKind::JumpPunch => AIR_PUNCH,
        ActionKind::JumpKick => AIR_KICK,
        ActionKind::Fireball => {
            if elapsed < 12.0 {
                lerp(STANCE, CAST_READY, elapsed / 9.0)
            } else {
                CAST
            }
        }
        ActionKind::Uppercut => {
            if elapsed < 4.0 {
                UPPER_READY
            } else {
                UPPER
            }
        }
        ActionKind::SpinKick => {
            // Seen from the side, the spin alternates the leading direction.
            let mut p = CYCLONE;
            if tick / 4 % 2 == 1 {
                p.foot_f = (-44.0, 54.0);
                p.foot_b = (6.0, 28.0);
                p.hand_f = (-24.0, 76.0);
                p.hand_b = (28.0, 76.0);
            }
            p
        }
        ActionKind::HitStun => FLINCH,
        ActionKind::AirKnockback => TUMBLE,
        ActionKind::KnockedDown => DOWN,
        ActionKind::Victory => cycle(&[CHEER, CHEER_B], 16),
    }
}

impl BrawlGame {
    pub fn render(&mut self) {
        let mut fb = std::mem::take(&mut self.framebuffer);
        let cv = &mut Canvas::screen(&mut fb);
        match self.mode {
            GameMode::Attract => self.draw_attract(cv),
            GameMode::CountrySelect => self.draw_country_select(cv),
            GameMode::VsIntro => self.draw_vs_intro(cv),
            GameMode::RoundIntro if self.mode_timer < ROUND_CARD_FRAMES => self.draw_round_card(cv),
            GameMode::RoundIntro | GameMode::Fighting | GameMode::RoundOver => self.draw_arena(cv),
            GameMode::BonusStage => self.draw_bonus(cv),
            GameMode::ContinuePrompt => self.draw_continue(cv),
            GameMode::VictoryEnding => self.draw_ending(cv),
            GameMode::NameEntry => self.draw_name_entry(cv),
            GameMode::GameOver => self.draw_game_over(cv),
        }
        self.framebuffer = fb;
    }

    fn credit_line(&self, cv: &mut Canvas, y: i32) {
        let text = if self.free_play { "FREE PLAY".to_owned() } else { format!("CREDIT {:02}", self.credits) };
        cv.centered(y, &text, 1, WHITE);
    }

    fn logo(cv: &mut Canvas, y: i32) {
        for (word, dy) in [("GLOBAL", 0), ("BRAWL", 34)] {
            let x = (384 - Canvas::text_width(word, 4)) / 2;
            for d in (1..5).rev() {
                cv.text(x + d, y + dy + d, word, 4, [120, 24, 24]);
            }
            cv.text(x, y + dy, word, 4, if dy == 0 { RED } else { GOLD });
        }
    }

    fn draw_attract(&mut self, cv: &mut Canvas) {
        match self.attract_phase {
            0 => self.draw_wall_intro(cv),
            1 => {
                cv.clear([8, 6, 16]);
                Self::logo(cv, 48);
                if self.mode_timer / 30 % 2 == 0 {
                    cv.centered(140, "PUSH START BUTTON", 1, BLUE);
                }
                cv.centered(160, "1 PLAYER  OR  PLAYER 1 VS PLAYER 2", 1, WHITE);
                self.credit_line(cv, 200);
            }
            2 => {
                cv.clear([10, 8, 30]);
                cv.centered(26, "BEST 5 FIGHTERS", 2, GOLD);
                for (i, e) in self.leaderboard.iter().enumerate() {
                    let name: String = e.initials.iter().collect();
                    let y = 66 + i as i32 * 22;
                    cv.text(92, y, &format!("{}  {:08}  {}", i + 1, e.score, name), 1, if i == 0 { RED } else { WHITE });
                }
                self.credit_line(cv, 200);
            }
            _ => {
                self.draw_arena(cv);
                if self.mode_timer / 30 % 2 == 0 {
                    cv.centered(52, "PUSH START", 1, WHITE);
                }
            }
        }
    }

    /// A fist breaks through a brick wall to reveal the title.
    fn draw_wall_intro(&mut self, cv: &mut Canvas) {
        let t = self.mode_timer;
        cv.clear([8, 6, 16]);
        if t >= 56 {
            Self::logo(cv, 58);
        }
        let burst = t.saturating_sub(56) as f32;
        for row in 0..15 {
            for col in -1..13 {
                let x = col * 32 + (row % 2) * 16;
                let y = row * 15;
                let (dx, dy) = ((x + 16 - 192) as f32, (y + 7 - 112) as f32);
                let d = (dx * dx + dy * dy).sqrt().max(1.0);
                // Bricks near the middle leave first and fall.
                let fly = (burst - d * 0.22).max(0.0);
                let px = x + (dx / d * fly * 6.0) as i32;
                let py = y + (dy / d * fly * 4.0 + fly * fly * 0.25) as i32;
                let tone = 1.0 - ((row * 7 + col * 3).rem_euclid(5)) as f32 * 0.05;
                cv.rect(px, py, 31, 14, shade([150, 72, 52], tone));
                cv.rect(px, py, 31, 2, shade([190, 110, 84], tone));
                cv.rect(px, py + 14, 32, 1, [90, 76, 70]);
                cv.rect(px + 31, py, 1, 15, [90, 76, 70]);
            }
        }
        if (30..80).contains(&t) {
            let r = (8 + (t - 30)).min(34) as i32;
            cv.disc(192, 112, r + 3, [30, 16, 20]);
            cv.disc(192, 112, r, ROSTER[0].skin);
            for k in 0..4 {
                cv.rect(192 - r + 6 + k * (r / 2), 112 - r / 3, r / 2 - 2, r / 2, shade(ROSTER[0].skin, 1.15));
            }
            cv.rect(192 - r + 4, 112 + r / 2, r * 2 - 8, r / 4, ROSTER[0].trim);
        }
    }

    fn flag(cv: &mut Canvas, country: usize, x: i32, y: i32, w: i32, h: i32) {
        match country {
            0 => {
                cv.rect(x, y, w, h, [240, 240, 240]);
                cv.disc(x + w / 2, y + h / 2, h * 3 / 10, [200, 20, 50]);
            }
            1 => {
                for i in 0..13 {
                    cv.rect(x, y + i * h / 13, w, h / 13 + 1, if i % 2 == 0 { [190, 30, 50] } else { [240, 240, 240] });
                }
                cv.rect(x, y, w * 2 / 5, h * 7 / 13, [40, 50, 110]);
                for r in 0..4 {
                    for c in 0..5 {
                        cv.rect(x + 3 + c * w / 13, y + 3 + r * h / 9, 2, 2, [240, 240, 240]);
                    }
                }
            }
            2 => {
                cv.rect(x, y, w, h, [216, 34, 30]);
                cv.text(x + 5, y + 4, "*", (h / 20).max(1), [250, 220, 40]);
                for (dx, dy) in [(5, 1), (6, 2), (6, 4), (5, 5)] {
                    cv.disc(x + dx * w / 16, y + dy * h / 11, (h / 24).max(1), [250, 220, 40]);
                }
            }
            3 => {
                cv.rect(x, y, w, h, [30, 50, 120]);
                for i in 0..w {
                    let dy = i * h / w;
                    for yy in [y + dy, y + h - 1 - dy] {
                        cv.rect(x + i, (yy - 3).max(y), 1, 7.min(y + h - yy + 3), [240, 240, 240]);
                        cv.rect(x + i, (yy - 1).max(y), 1, 2, [200, 30, 50]);
                    }
                }
                cv.rect(x + w / 2 - 8, y, 16, h, [240, 240, 240]);
                cv.rect(x, y + h / 2 - 8, w, 16, [240, 240, 240]);
                cv.rect(x + w / 2 - 4, y, 8, h, [200, 30, 50]);
                cv.rect(x, y + h / 2 - 4, w, 8, [200, 30, 50]);
            }
            _ => {
                for (i, c) in [[170, 30, 50], [240, 240, 240], [40, 46, 110], [40, 46, 110], [240, 240, 240], [170, 30, 50]].iter().enumerate() {
                    cv.rect(x, y + i as i32 * h / 6, w, h / 6 + 1, *c);
                }
            }
        }
    }

    fn draw_country_select(&mut self, cv: &mut Canvas) {
        cv.clear([10, 8, 24]);
        cv.frame(60, 18, 264, 196, [170, 140, 60]);
        cv.frame(62, 20, 260, 192, [110, 90, 40]);
        cv.centered(10, " COUNTRY SELECT ", 2, BLUE);
        // Screen slots: Japan, USA, England, China.
        for (slot, country) in [0, 1, 3, 2].into_iter().enumerate() {
            let x = 92 + (slot as i32 % 2) * 118;
            let y = 44 + (slot as i32 / 2) * 82;
            if slot == self.selected_country && self.mode_timer / 8 % 4 != 3 {
                cv.rect(x - 5, y - 5, 92, 62, GOLD);
                cv.rect(x - 2, y - 2, 86, 56, [10, 8, 24]);
            }
            Self::flag(cv, country, x, y, 82, 52);
            cv.text(x + (82 - Canvas::text_width(COUNTRY_NAMES[country], 1)) / 2, y + 61, COUNTRY_NAMES[country], 1, WHITE);
        }
    }

    fn draw_vs_intro(&mut self, cv: &mut Canvas) {
        cv.gradient(0, 224, [10, 12, 28], [22, 10, 26]);
        let stage = STAGES[self.current_stage_idx];
        if !self.versus_2p && self.mode_timer < VS_FLAG_FRAMES {
            let grow = (self.mode_timer as i32 * 6).min(100);
            let (w, h) = (40 + grow * 8 / 10, 26 + grow / 2);
            Self::flag(cv, stage.country_idx, 192 - w / 2, 100 - h / 2, w, h);
            cv.centered(150, stage.country_name, 2, WHITE);
            return;
        }
        let l0 = &ROSTER[self.fighters[0].char_id];
        let l1 = &ROSTER[self.fighters[1].char_id];
        // Dramatic colored spotlight glows behind each fighter portrait.
        let g0 = mix(l0.top, l0.trim, 0.25);
        let g1 = mix(l1.top, l1.trim, 0.25);
        cv.glow(96.0, 96.0, 110.0, 88.0, g0, 0.42);
        cv.glow(288.0, 96.0, 110.0, 88.0, g1, 0.42);

        // Metallic portrait framing backing strips.
        cv.panel(18, 22, 152, 122, [28, 32, 54], [14, 14, 28]);
        cv.panel(214, 22, 152, 122, [28, 32, 54], [14, 14, 28]);
        cv.glow(94.0, 88.0, 74.0, 58.0, g0, 0.34);
        cv.glow(290.0, 88.0, 74.0, 58.0, g1, 0.34);

        for (i, px, flip) in [(0, 19, false), (1, 215, true)] {
            portraits::draw(cv, self.fighters[i].char_id, px, 23, 150, 118, flip);
        }
        // Crisp beveled metallic borders around each portrait (drawn over the bottom crop).
        cv.frame(18, 22, 152, 120, [196, 206, 228]);
        cv.frame(19, 23, 150, 118, [70, 78, 108]);
        cv.frame(214, 22, 152, 120, [196, 206, 228]);
        cv.frame(215, 23, 150, 118, [70, 78, 108]);

        // Nameplate bar.
        cv.panel(66, 156, 252, 26, [84, 88, 114], [34, 34, 52]);
        cv.frame(66, 156, 252, 26, [222, 228, 244]);
        cv.frame(67, 157, 250, 24, [110, 114, 136]);
        let (a, b) = (l0.name, l1.name);
        cv.text(78, 166, a, 1, GOLD);
        cv.text(306 - Canvas::text_width(b, 1), 166, b, 1, GOLD);

        // Radiant crimson-gold "VS" emblem.
        cv.glow(192.0, 98.0, 36.0, 28.0, [240, 72, 42], 0.55);
        cv.text((384 - Canvas::text_width("VS", 3)) / 2 + 2, 90, "VS", 3, [120, 20, 24]);
        cv.centered(88, "VS", 3, GOLD);
        cv.centered(195, stage.country_name, 1, WHITE);
    }

    fn draw_round_card(&mut self, cv: &mut Canvas) {
        cv.clear([16, 16, 18]);
        cv.centered(104, &format!("ROUND  {}", self.round_number), 2, GOLD);
        // The card slides away to the left.
        let wipe = self.mode_timer.saturating_sub(ROUND_CARD_FRAMES - 18) as i32 * 22;
        if wipe > 0 {
            cv.rect(384 - wipe, 0, wipe, 224, [0, 0, 0]);
        }
    }

    fn draw_projectiles_and_sparks(&mut self, cv: &mut Canvas) {
        for p in &self.projectiles {
            let x = (p.x - self.camera_x) as i32;
            let y = p.y as i32;
            let dir = if p.vx > 0.0 { 1 } else { -1 };
            let flick = (p.frame / 3 % 2) as i32;
            if p.kind == ProjectileKind::Blade {
                let (a, b) = if p.frame / 2 % 2 == 0 { (9, 2) } else { (6, 6) };
                for (sx, sy) in [(1, 1), (1, -1)] {
                    cv.tri((x - a * sx, y - a * sy), (x + b * sx, y - b * sy), (x + a * sx, y + a * sy), [190, 196, 214]);
                }
                cv.disc(x, y, 3, [70, 70, 90]);
                continue;
            }
            let core = match (p.kind, p.palette) {
                (ProjectileKind::Fireball, 1) => [255, 140, 40],
                (ProjectileKind::Fireball, _) => [60, 220, 230],
                _ => [230, 70, 220],
            };
            cv.glow(x as f32, y as f32, 30.0, 24.0, core, 0.6);
            for k in (1..5).rev() {
                cv.disc(x - dir * k * 8, y + (k % 2) * (flick * 4 - 2), 9 - k, shade(core, 1.0 - k as f32 * 0.14));
            }
            cv.disc(x, y, 11 + flick, core);
            cv.disc(x + dir * 2, y - 1, 7, mix(core, WHITE, 0.55));
            cv.disc(x + dir * 3, y - 2, 3, WHITE);
        }
        for s in &self.sparks {
            let x = (s.x - self.camera_x) as i32;
            let y = s.y as i32;
            let r = if s.large { 16 } else { 10 } - i32::from(s.timer % 3) * 2;
            cv.glow(x as f32, y as f32, r as f32 * 1.8, r as f32 * 1.8, [255, 210, 120], 0.75);
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                cv.tri((x + dx * r, y + dy * r), (x - dy * 3, y + dx * 3), (x + dy * 3, y - dx * 3), GOLD);
            }
            cv.disc(x, y, r / 3, WHITE);
        }
    }

    fn draw_fighters(&mut self, cv: &mut Canvas) {
        // Soft contact shadows, shrinking as a fighter leaves the ground and widening when knocked down.
        for f in &self.fighters {
            let lift = ((208.0 - f.y) / 160.0).clamp(0.0, 0.7);
            let base_rx = if f.action == ActionKind::KnockedDown { 52.0 } else { 36.0 };
            cv.glow(f.x - self.camera_x, 209.0, base_rx * (1.0 - lift), 7.0 * (1.0 - lift), [10, 4, 18], 0.85 * (1.0 - lift));
        }
        for slot in [1, 0] {
            let f = &self.fighters[slot];
            if f.invuln_timer > 0 && f.invuln_timer & 2 != 0 && f.hp > 0 {
                continue;
            }
            if sprites::has_sprite(f.char_id) {
                sprites::draw_fighter(
                    cv,
                    f.char_id,
                    f.action,
                    f.anim_tick,
                    f.action_timer,
                    f.action_total,
                    f.airborne(),
                    f.vx,
                    f.vy,
                    f.x - self.camera_x,
                    f.y,
                    !f.facing_right,
                );
            } else {
                puppet::draw(cv, &ROSTER[f.char_id % ROSTER.len()], pose_for(f), f.x - self.camera_x, f.y, !f.facing_right);
            }
        }
    }

    fn draw_arena(&mut self, cv: &mut Canvas) {
        stages::draw(cv, self.current_stage_idx, self.camera_x, self.frame_count);
        self.draw_fighters(cv);
        self.draw_projectiles_and_sparks(cv);
        self.draw_hud(cv);

        match self.mode {
            GameMode::RoundIntro if self.mode_timer >= ROUND_FIGHT_CUE => cv.centered(66, "FIGHT!", 2, RED),
            GameMode::RoundOver => {
                if self.round_time_bcd == 0 && self.fighters[0].hp > 0 && self.fighters[1].hp > 0 {
                    cv.centered(52, "TIME OVER", 2, RED);
                }
                let winner = usize::from(self.fighters[0].hp < self.fighters[1].hp);
                let round = self.round_number.min(5);
                cv.centered(70, &format!("{} TAKES ROUND {round}", ROSTER[self.fighters[winner].char_id].name), 1, BLUE);
            }
            _ => {}
        }
    }

    fn draw_hud(&mut self, cv: &mut Canvas) {
        cv.text(8, 4, "1P", 1, GOLD);
        cv.text(28, 4, &format!("{:08}", self.p1_score), 1, BLUE);
        cv.text(152, 4, &format!("HI {:08}", self.high_score), 1, BLUE);
        cv.text(288, 4, "2P", 1, GOLD);
        cv.text(308, 4, &format!("{:08}", self.p2_score), 1, BLUE);

        // Both vitality gauges sit in the middle, one above the other.
        for (i, y) in [(0, 17), (1, 28)] {
            let f = &self.fighters[i];
            let name = ROSTER[f.char_id].name;
            cv.text(172 - Canvas::text_width(name, 1), y, name, 1, GOLD);
            let hp = f.hp.clamp(0, MAX_HP);
            cv.panel(176, y, MAX_HP + 2, 8, [220, 220, 230], [90, 90, 110]);
            cv.panel(177, y + 1, MAX_HP, 6, [110, 10, 26], [190, 30, 46]);
            cv.panel(177, y + 1, hp, 6, [255, 236, 120], [214, 130, 20]);
        }
        // Round wins, at the two edges.
        for (i, x) in [(0, 20), (1, 336)] {
            for k in 0..2 {
                let lit = self.fighters[i].rounds_won > k;
                cv.rect(x + i32::from(k) * 16, 18, 13, 16, [110, 110, 190]);
                cv.disc(x + 6 + i32::from(k) * 16, 26, 4, if lit { RED } else { [220, 220, 240] });
            }
        }
        cv.text(12, 214, &format!("TIME {:03}", self.round_time_bcd), 1, WHITE);
        if !self.versus_2p && self.mode != GameMode::Attract && self.frame_count / 30 % 2 == 0 {
            cv.text(if self.human_side == 0 { 292 } else { 100 }, 214, "PUSH START", 1, WHITE);
        }
    }

    fn draw_bonus(&mut self, cv: &mut Canvas) {
        stages::dojo(cv, self.frame_count);
        let hero_id = usize::from(self.human_side != 0);
        let pose = if self.bonus_locked { 2 } else { 0 };
        let ox = if self.bonus_locked { 12.0 } else { -self.bonus_meter * 6.0 };
        sprites::draw_fighter_pose(cv, hero_id, pose, 140.0 + ox, 208.0, 1.0, 1.0, 0.0, false);
        // A stack of roof tiles on two blocks; broken ones sag in the middle.
        cv.rect(184, 184, 12, 24, [110, 110, 118]);
        cv.rect(236, 184, 12, 24, [110, 110, 118]);
        let broken = if self.bonus_locked { (self.bonus_broken_level as i32 + 1) * 3 } else { 0 };
        for i in 0..12 {
            let y = 178 - i * 6;
            if i >= 12 - broken {
                cv.tri((184, y), (214, y + 12), (214, y + 17), [170, 90, 60]);
                cv.tri((248, y), (218, y + 12), (218, y + 17), [150, 78, 52]);
            } else {
                cv.rect(184, y, 64, 5, [170, 90, 60]);
                cv.rect(184, y, 64, 1, [220, 140, 96]);
            }
        }
        cv.centered(16, "BONUS STAGE  BREAK TILES!", 1, GOLD);
        cv.rect(111, 43, 162, 12, WHITE);
        cv.rect(112, 44, 160, 10, [30, 34, 52]);
        let fill = (self.bonus_meter.clamp(0.0, 1.0) * 160.0) as i32;
        cv.rect(112, 44, fill, 10, if self.bonus_meter > 0.82 { RED } else { [60, 225, 110] });
        if self.bonus_locked {
            cv.centered(62, &format!("BROKEN {:02}   BONUS {:05}!", broken, broken * 1000), 1, WHITE);
        } else {
            cv.centered(62, "PRESS PUNCH AT FULL POWER", 1, WHITE);
        }
    }

    fn draw_continue(&mut self, cv: &mut Canvas) {
        stages::dojo(cv, self.frame_count);
        cv.dim(0, 0, 384, 224);
        let loser_id = usize::from(self.human_side != 0);
        sprites::draw_fighter_knocked_down(cv, loser_id, 192.0, 204.0, false);
        let count = 9u32.saturating_sub(self.mode_timer / 60);
        cv.centered(34, "CONTINUE ?", 3, GOLD);
        cv.centered(72, &count.to_string(), 5, RED);
        cv.centered(208, "PUSH START BUTTON", 1, WHITE);
        self.credit_line(cv, 118);
    }

    fn draw_ending(&mut self, cv: &mut Canvas) {
        stages::draw(cv, 9, 120.0, self.frame_count);
        let hero_id = usize::from(self.human_side != 0);
        let hero = &ROSTER[hero_id];
        let pose = if (self.mode_timer / 16) % 2 == 0 { 4 } else { 0 };
        sprites::draw_fighter_pose(cv, hero_id, pose, 192.0, 208.0, 1.0, 1.0, 0.0, false);
        cv.dim(20, 14, 344, 60);
        cv.centered(22, "CONGRATULATIONS!", 2, GOLD);
        cv.centered(46, &format!("{} IS THE NEW CHAMPION", hero.name), 1, WHITE);
        cv.centered(60, "OF THE GLOBAL BRAWL", 1, BLUE);
    }

    fn draw_name_entry(&mut self, cv: &mut Canvas) {
        cv.clear([10, 8, 30]);
        cv.centered(36, "ENTER YOUR INITIALS", 2, GOLD);
        cv.centered(70, &format!("SCORE  {:08}", self.p1_score.max(self.p2_score)), 1, WHITE);
        for i in 0..3 {
            let x = 140 + i as i32 * 40;
            let current = i == self.name_entry_pos;
            let color = if current && self.mode_timer / 8 % 2 == 0 { RED } else { WHITE };
            cv.text(x, 106, &self.name_entry_initials[i].to_string(), 3, color);
            if current {
                cv.rect(x, 134, 21, 3, RED);
            }
        }
        cv.centered(180, "JOYSTICK: LETTER   PUNCH: OK", 1, BLUE);
    }

    fn draw_game_over(&mut self, cv: &mut Canvas) {
        cv.clear([8, 6, 16]);
        cv.centered(80, "GAME OVER", 4, RED);
        cv.centered(150, "GLOBAL BRAWL", 2, GOLD);
    }
}
