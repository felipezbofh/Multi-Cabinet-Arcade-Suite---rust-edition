//! Faithful Rust port of Donkey Kong (224x256) from `donkey_kong_arcade-master`.
//! Features all 4 arcade stages (25m Barrels, 50m Pie Factory, 75m Elevators, 100m Rivets),
//! full cutscenes, "HOW HIGH CAN YOU GET?" intermissions, hammer powerups, Pauline rescue,
//! embedded 19-track PCM WAV audio mixer, and classic Name Registration + Free Play.

use crate::common::{wants_start, ScoreTracker};
use crate::dk_arcade::assets::fonts::{glyph_8x8, TextColor, TEXT_COLOR_PALETTE};
use crate::dk_arcade::assets::sounds::{PcmAudioMixer, SoundId};
use crate::dk_arcade::assets::sprites::{palette_rgba, sheet_pixels, SpriteSheetId};
use crate::dk_arcade::backend::{Audio, Renderer, Rgb};
use crate::dk_arcade::core::gamepad::{ControllerProfile, ControllerStatusSnapshot, ResolvedProfile};
use crate::dk_arcade::core::global::GlobalSettings;
use crate::dk_arcade::core::input::{Action, InputState as DkInputState};
use crate::dk_arcade::core::math::{Rect, Vec2f};
use crate::dk_arcade::core::rand::Xorwow;
use crate::dk_arcade::game::GameSession;
use crate::dk_arcade::hiscores::{HiscoresState, NameRegState};
use crate::dk_arcade::hud::{HudState, HudStats};
use crate::dk_arcade::menu::MenuState;
use crate::dk_arcade::title::TitleState;
use arcade_core::{
    ArcadeGame, Canvas, Color, ControllerProfileKind, FrameStatus, GameContext, GameId,
};

const FIXED_DT: f32 = 1.0 / 60.0;

struct CanvasRenderer<'a> {
    canvas: &'a mut Canvas,
}

impl<'a> CanvasRenderer<'a> {
    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        let [sr, sg, sb, sa] = rgba;
        if sa == 0 || x < 0 || y < 0 {
            return;
        }
        let ux = x as usize;
        let uy = y as usize;
        if ux >= self.canvas.width || uy >= self.canvas.height {
            return;
        }
        let idx = (uy * self.canvas.width + ux) * 4;
        if sa == 255 {
            self.canvas.pixels[idx] = sr;
            self.canvas.pixels[idx + 1] = sg;
            self.canvas.pixels[idx + 2] = sb;
            self.canvas.pixels[idx + 3] = 255;
        } else {
            let a = sa as u16;
            let inv = 255 - a;
            self.canvas.pixels[idx] =
                ((sr as u16 * a + self.canvas.pixels[idx] as u16 * inv) / 255) as u8;
            self.canvas.pixels[idx + 1] =
                ((sg as u16 * a + self.canvas.pixels[idx + 1] as u16 * inv) / 255) as u8;
            self.canvas.pixels[idx + 2] =
                ((sb as u16 * a + self.canvas.pixels[idx + 2] as u16 * inv) / 255) as u8;
            self.canvas.pixels[idx + 3] = 255;
        }
    }
}

impl Renderer for CanvasRenderer<'_> {
    fn draw_sprite_region(
        &mut self,
        sheet: SpriteSheetId,
        clip: Rect,
        dest: Vec2f,
        flip_x: bool,
        flip_y: bool,
    ) {
        let (sheet_w, sheet_h, data) = sheet_pixels(sheet);
        if sheet_w == 0 || sheet_h == 0 {
            return;
        }
        let sx0 = clip.x.round() as i32;
        let sy0 = clip.y.round() as i32;
        let w = clip.w.round() as i32;
        let h = clip.h.round() as i32;
        if w <= 0 || h <= 0 {
            return;
        }
        let dx0 = dest.x.round() as i32;
        let dy0 = dest.y.round() as i32;

        for dy in 0..h {
            let sy = sy0 + if flip_y { h - 1 - dy } else { dy };
            if sy < 0 || sy as usize >= sheet_h {
                continue;
            }
            let row_off = (sy as usize) * sheet_w;
            for dx in 0..w {
                let sx = sx0 + if flip_x { w - 1 - dx } else { dx };
                if sx < 0 || sx as usize >= sheet_w {
                    continue;
                }
                let pidx = data[row_off + sx as usize];
                if pidx != 0 {
                    self.blend_px(dx0 + dx, dy0 + dy, palette_rgba(pidx));
                }
            }
        }
    }

    fn draw_text(&mut self, left_px: f32, top_px: f32, text: &str, color: TextColor) {
        let rgb = TEXT_COLOR_PALETTE[color as usize];
        let col = Color::rgb(rgb.r, rgb.g, rgb.b);
        let mut cursor_x = left_px.round() as i32;
        let top_y = top_px.round() as i32;
        for ch in text.chars() {
            let rows = glyph_8x8(ch);
            for (py, &bits) in rows.iter().enumerate() {
                if bits == 0 {
                    continue;
                }
                for px in 0..8i32 {
                    if (bits >> (7 - px)) & 1 != 0 {
                        self.canvas.set_px(cursor_x + px, top_y + py as i32, col);
                    }
                }
            }
            cursor_x += 8;
        }
    }

    fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: Rgb) {
        let col = Color::rgb(color.r, color.g, color.b);
        let th = thickness.round().max(1.0) as i32;
        let half = th / 2;
        let dx = x2 - x1;
        let dy = y2 - y1;
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = (x1 + dx * t).round() as i32;
            let y = (y1 + dy * t).round() as i32;
            self.canvas.fill_rect(x - half, y - half, th, th, col);
        }
    }

    fn draw_rect_outline(
        &mut self,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        thickness: f32,
        color: Rgb,
    ) {
        let col = Color::rgb(color.r, color.g, color.b);
        let l = left.round() as i32;
        let t = top.round() as i32;
        let r = right.round() as i32;
        let b = bottom.round() as i32;
        let w = (r - l).max(1);
        let h = (b - t).max(1);
        let th = thickness.round().max(1.0) as i32;
        self.canvas.fill_rect(l, t, w, th, col);
        self.canvas.fill_rect(l, b - th, w, th, col);
        self.canvas.fill_rect(l, t, th, h, col);
        self.canvas.fill_rect(r - th, t, th, h, col);
    }

    fn draw_rect_filled(&mut self, left: f32, top: f32, right: f32, bottom: f32, color: Rgb) {
        let col = Color::rgb(color.r, color.g, color.b);
        let l = left.round() as i32;
        let t = top.round() as i32;
        let r = right.round() as i32;
        let b = bottom.round() as i32;
        self.canvas
            .fill_rect(l, t, (r - l).max(1), (b - t).max(1), col);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppState {
    Title,
    Menu,
    Game,
    NameReg,
}

pub struct DonkeyKongGame {
    app_state: AppState,
    rng: Xorwow,
    global: GlobalSettings,
    mixer: PcmAudioMixer,
    dk_input: DkInputState,
    title: TitleState,
    menu: MenuState,
    session: GameSession,
    hud: HudState,
    hiscores: HiscoresState,
    name_reg: NameRegState,
    tracker: ScoreTracker,
    accum: f32,

    // Held-state trackers for clean single-edge conversion from any InputState pattern
    prev_left: bool,
    prev_right: bool,
    prev_up: bool,
    prev_down: bool,
    prev_jump_down: bool,
    prev_act1_just: bool,
    prev_act2_just: bool,
    prev_start_down: bool,
    prev_start_just: bool,
}

impl Default for DonkeyKongGame {
    fn default() -> Self {
        Self::new()
    }
}

impl DonkeyKongGame {
    pub fn new() -> Self {
        let mut g = Self {
            app_state: AppState::Title,
            rng: Xorwow::from_seed(0x1981_0709),
            global: GlobalSettings {
                is_classic_mode: true,
                ..GlobalSettings::default()
            },
            mixer: PcmAudioMixer::new(),
            dk_input: DkInputState::new(),
            title: TitleState::new(),
            menu: MenuState::new(),
            session: GameSession::new(),
            hud: HudState::new(),
            hiscores: HiscoresState::new(),
            name_reg: NameRegState::new(),
            tracker: ScoreTracker::default(),
            accum: 0.0,
            prev_left: false,
            prev_right: false,
            prev_up: false,
            prev_down: false,
            prev_jump_down: false,
            prev_act1_just: false,
            prev_act2_just: false,
            prev_start_down: false,
            prev_start_just: false,
        };
        g.title.on_enter();
        g.mixer.play_sound(SoundId::Boot, 1.0, false, 0.85);
        g
    }

    #[inline]
    fn sync_dir_action(
        dk_input: &mut DkInputState,
        move_action: Action,
        menu_action: Action,
        down: bool,
        prev: &mut bool,
    ) {
        if down && !*prev {
            dk_input.record_gamepad_action_pressed(move_action);
            dk_input.record_gamepad_action_pressed(menu_action);
        } else if !down && *prev {
            dk_input.record_gamepad_action_released(move_action);
            dk_input.record_gamepad_action_released(menu_action);
        }
        *prev = down;
    }

    fn resolve_profile(profile: ControllerProfileKind) -> ResolvedProfile {
        match profile {
            ControllerProfileKind::Ps5DualSense => ResolvedProfile::Ps5,
            ControllerProfileKind::Xbox => ResolvedProfile::Xbox,
            ControllerProfileKind::Generic => ResolvedProfile::Generic,
        }
    }
}

impl ArcadeGame for DonkeyKongGame {
    fn id(&self) -> GameId {
        GameId::DonkeyKong
    }

    fn reset(&mut self) {
        self.session.stop_audio(&mut self.mixer);
        self.mixer.stop_all();
        self.app_state = AppState::Title;
        self.rng = Xorwow::from_seed(0x1981_0709);
        self.dk_input = DkInputState::new();
        self.title.on_enter();
        self.hud = HudState::new();
        self.tracker.reset();
        self.accum = 0.0;
        self.prev_left = false;
        self.prev_right = false;
        self.prev_up = false;
        self.prev_down = false;
        self.prev_jump_down = false;
        self.prev_act1_just = false;
        self.prev_act2_just = false;
        self.prev_start_down = false;
        self.prev_start_just = false;
        self.mixer.play_sound(SoundId::Boot, 1.0, false, 0.85);
    }

    fn update(&mut self, ctx: &mut GameContext<'_>) -> FrameStatus {
        self.hiscores
            .sync_external_high(ctx.high_score.min(i32::MAX as u64) as i32);

        let left = ctx.input.left || ctx.input.axis_x < -0.35;
        let right = ctx.input.right || ctx.input.axis_x > 0.35;
        let up = ctx.input.up || ctx.input.axis_y < -0.45;
        let down = ctx.input.down || ctx.input.axis_y > 0.45;

        let jump_down = ctx.input.action1 || ctx.input.action2 || ctx.input.pointer_click;
        let jump_edge = (jump_down && !self.prev_jump_down)
            || (ctx.input.action1_just && !self.prev_act1_just)
            || (ctx.input.action2_just && !self.prev_act2_just);

        let start_down = ctx.input.start || ctx.p2_input.start;
        let start_just = ctx.input.start_just || ctx.p2_input.start_just;
        let start_edge =
            (start_down && !self.prev_start_down) || (start_just && !self.prev_start_just);

        self.prev_jump_down = jump_down;
        self.prev_act1_just = ctx.input.action1_just;
        self.prev_act2_just = ctx.input.action2_just;
        self.prev_start_down = start_down;
        self.prev_start_just = start_just;

        let any_start_edge = (start_edge || jump_edge) && wants_start(ctx);

        Self::sync_dir_action(
            &mut self.dk_input,
            Action::MoveLeft,
            Action::MenuPrev,
            left,
            &mut self.prev_left,
        );
        Self::sync_dir_action(
            &mut self.dk_input,
            Action::MoveRight,
            Action::MenuNext,
            right,
            &mut self.prev_right,
        );
        Self::sync_dir_action(
            &mut self.dk_input,
            Action::ClimbUp,
            Action::MenuUp,
            up,
            &mut self.prev_up,
        );
        Self::sync_dir_action(
            &mut self.dk_input,
            Action::ClimbDown,
            Action::MenuDown,
            down,
            &mut self.prev_down,
        );

        let mut pending_start = any_start_edge;
        let mut pending_jump = jump_edge;
        let mut pending_back = ctx.input.action2_just;

        let mut steps = 0usize;
        if (ctx.dt - FIXED_DT).abs() < 0.001 && self.accum < FIXED_DT {
            self.accum = FIXED_DT;
        } else {
            self.accum = (self.accum + ctx.dt.min(0.1)).min(0.1);
        }

        while self.accum + 1e-6 >= FIXED_DT && steps < 4 {
            self.accum -= FIXED_DT;

            let started_game_this_step;
            match self.app_state {
                AppState::Title | AppState::Menu => {
                    started_game_this_step = pending_start || pending_jump;
                    if started_game_this_step {
                        pending_start = false;
                        pending_jump = false;
                        self.dk_input.update_key_states();
                        self.mixer.stop_all();
                        self.app_state = AppState::Game;
                        self.session.on_enter(
                            &self.dk_input,
                            &mut self.rng,
                            &self.global,
                            &mut self.mixer,
                        );
                    } else if self.app_state == AppState::Title {
                        self.title.update(FIXED_DT);
                        if self.title.is_done() {
                            self.app_state = AppState::Menu;
                            self.menu.on_enter();
                        }
                    } else {
                        self.menu.update(FIXED_DT, &self.dk_input);
                        if self.menu.is_title_time() {
                            self.app_state = AppState::Title;
                            self.title.on_enter();
                        }
                    }
                }
                AppState::Game => {
                    started_game_this_step = false;
                    if pending_jump {
                        pending_jump = false;
                        self.dk_input.record_gamepad_action_pressed(Action::Jump);
                        self.dk_input
                            .record_gamepad_action_pressed(Action::SkipCutscene);
                    } else if pending_start {
                        pending_start = false;
                        self.dk_input
                            .record_gamepad_action_pressed(Action::SkipCutscene);
                    }

                    self.session.update(
                        FIXED_DT,
                        &self.dk_input,
                        &mut self.rng,
                        &self.global,
                        &mut self.mixer,
                    );
                    if self.session.is_done() {
                        self.session.stop_audio(&mut self.mixer);
                        let stats = self.session.get_game_stats();
                        if self.hiscores.is_hiscore(stats.score) {
                            self.app_state = AppState::NameReg;
                            self.name_reg.on_enter(stats.score);
                        } else {
                            self.app_state = AppState::Title;
                            self.title.on_enter();
                        }
                    }
                }
                AppState::NameReg => {
                    started_game_this_step = false;
                    if pending_jump || pending_start {
                        pending_jump = false;
                        pending_start = false;
                        self.dk_input
                            .record_gamepad_action_pressed(Action::MenuEnter);
                    }
                    if pending_back {
                        pending_back = false;
                        self.dk_input
                            .record_gamepad_action_pressed(Action::MenuBack);
                    }
                    self.name_reg
                        .update(FIXED_DT, &self.dk_input, &mut self.hiscores);
                    if self.name_reg.is_done() {
                        self.app_state = AppState::Title;
                        self.title.on_enter();
                    }
                }
            }

            let _ = started_game_this_step;
            self.hud.update(FIXED_DT);
            self.dk_input.update_key_states();
            self.mixer.mix_frame(ctx.sample_rate, ctx.pcm_out);
            steps += 1;
        }

        let stats = self.session.get_game_stats();
        let in_game = matches!(self.app_state, AppState::Game | AppState::NameReg);
        let score = if in_game {
            stats.score.max(0) as u64
        } else {
            0
        };
        let stage = stats.level_number.max(1) as u32;
        let lives = if self.app_state == AppState::Game {
            stats.life_count.max(0)
        } else {
            0
        };
        self.tracker.build_status(score, stage, lives, in_game)
    }

    fn render(&self, canvas: &mut Canvas, profile: ControllerProfileKind) {
        canvas.clear(Color::BLACK);
        let mut renderer = CanvasRenderer { canvas };

        let stats = self.session.get_game_stats();
        let high_score = self.hiscores.get_top_hiscore().max(stats.score);
        let mut hud_stats = HudStats {
            high_score,
            current_score: stats.score,
            level_number: stats.level_number,
            life_count: stats.life_count,
        };

        match self.app_state {
            AppState::Title => {
                hud_stats.level_number = 0;
                hud_stats.life_count = 0;
                self.title.draw(&mut renderer);
            }
            AppState::Menu => {
                hud_stats.level_number = 0;
                hud_stats.life_count = 0;
                let snapshot = ControllerStatusSnapshot {
                    configured_profile: ControllerProfile::Auto,
                    active_profile: Self::resolve_profile(profile),
                    connected_count: 1,
                    primary_name: String::new(),
                };
                self.menu
                    .draw_with_controller(&mut renderer, &self.hiscores, &snapshot);
            }
            AppState::Game => {
                self.session.draw(&mut renderer, &self.global);
            }
            AppState::NameReg => {
                hud_stats.level_number = 0;
                hud_stats.life_count = 0;
                self.name_reg.draw(&mut renderer, &self.hiscores);
            }
        }

        self.hud.draw(&mut renderer, hud_stats);
        let mut gpu = crate::gpu_shared::GpuAccelerator::new();
        gpu.process_rgba_frame(&mut canvas.pixels, canvas.width, canvas.height, false);
    }
}
