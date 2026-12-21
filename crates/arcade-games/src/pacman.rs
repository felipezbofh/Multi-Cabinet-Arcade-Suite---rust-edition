//! Standalone native Rust Pac-Man (224x288) integrated from `/Users/felipe/Downloads/pacman`
//! with Apple Metal GPU framebuffer offload (`gpu_shared::GpuAccelerator`).

use crate::common::{dir_4_maze, wants_start, ScoreTracker};
use crate::gpu_shared::GpuAccelerator;
use crate::pacman_ref::audio::SAMPLE_RATE as PACMAN_SAMPLE_RATE;
use crate::pacman_ref::engine::{
    GameInputs, GameMode, PacmanGame as RefPacman, SCREEN_HEIGHT, SCREEN_WIDTH,
};
use arcade_core::{
    ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId, InputState,
};

const STEP_DT: f32 = 1.0 / 60.0;

pub struct PacManGame {
    inner: RefPacman,
    gpu: GpuAccelerator,
    present_fb: Vec<u8>,
    tracker: ScoreTracker,
    accum: f32,
}

impl Default for PacManGame {
    fn default() -> Self {
        Self::new()
    }
}

impl PacManGame {
    pub fn new() -> Self {
        let inner = RefPacman::new(true);
        let mut present_fb = inner.framebuffer.clone();
        let mut gpu = GpuAccelerator::new();
        gpu.process_rgba_frame(&mut present_fb, SCREEN_WIDTH, SCREEN_HEIGHT, false);
        Self {
            inner,
            gpu,
            present_fb,
            tracker: ScoreTracker::default(),
            accum: 0.0,
        }
    }

    #[inline]
    fn maze_dirs(inp: &InputState, cur_dx: i32, cur_dy: i32) -> (bool, bool, bool, bool) {
        let (dx, dy) = dir_4_maze(inp, cur_dx, cur_dy);
        (dy < 0, dy > 0, dx < 0, dx > 0)
    }

    fn push_resampled_pcm(src: &[f32], target_rate: u32, dst: &mut Vec<f32>) {
        if src.is_empty() {
            return;
        }
        if target_rate == PACMAN_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / PACMAN_SAMPLE_RATE as f64;
        let out_len = ((src.len() as f64) * ratio).round().max(1.0) as usize;
        let last = src.len() - 1;
        for i in 0..out_len {
            let pos = (i as f64) / ratio;
            let idx = (pos.floor() as usize).min(last);
            let next = (idx + 1).min(last);
            let frac = (pos - idx as f64) as f32;
            dst.push(src[idx] + (src[next] - src[idx]) * frac);
        }
    }
}

impl ArcadeGame for PacManGame {
    fn id(&self) -> GameId {
        GameId::PacMan
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefPacman::new(true);
        self.inner.high_score = hi;
        self.present_fb.copy_from_slice(&self.inner.framebuffer);
        self.gpu
            .process_rgba_frame(&mut self.present_fb, SCREEN_WIDTH, SCREEN_HEIGHT, false);
        self.tracker.reset();
        self.accum = 0.0;
    }

    fn update(&mut self, ctx: &mut GameContext<'_>) -> FrameStatus {
        let ext_hi = ctx.high_score.min(u32::MAX as u64) as u32;
        if ext_hi > self.inner.high_score {
            self.inner.high_score = ext_hi;
        }

        let mut steps = 0usize;
        if (ctx.dt - STEP_DT).abs() < 0.001 && self.accum < STEP_DT {
            self.accum = STEP_DT;
        } else {
            self.accum = (self.accum + ctx.dt.min(0.1)).min(0.1);
        }

        while self.accum + 1e-6 >= STEP_DT && steps < 4 {
            self.accum -= STEP_DT;
            let in_attract = self.inner.mode == GameMode::Attract;
            let (cur_dx, cur_dy) = self.inner.pac_dir.delta();
            let (up, down, left, right) = Self::maze_dirs(ctx.input, cur_dx, cur_dy);
            let (p2_up, p2_down, p2_left, p2_right) =
                Self::maze_dirs(ctx.p2_input, cur_dx, cur_dy);

            let first_step = steps == 0;
            let start2 = in_attract && first_step && ctx.p2_input.start_just;
            let start1 = in_attract && first_step && !start2 && wants_start(ctx);

            let inputs = GameInputs {
                up,
                down,
                left,
                right,
                p2_up,
                p2_down,
                p2_left,
                p2_right,
                start1,
                start2,
                coin1: false,
                coin2: false,
            };

            self.inner.step_frame(inputs);
            Self::push_resampled_pcm(&self.inner.audio_samples, ctx.sample_rate, ctx.pcm_out);
            steps += 1;
        }

        if steps > 0 {
            self.present_fb.copy_from_slice(&self.inner.framebuffer);
            self.gpu
                .process_rgba_frame(&mut self.present_fb, SCREEN_WIDTH, SCREEN_HEIGHT, false);
        }

        let in_game = self.inner.mode != GameMode::Attract;
        let cur = self.inner.cur_player();
        let score = u64::from(cur.score);
        let stage = u32::from(cur.stage.max(1));
        let lives = i32::from(cur.lives);
        self.tracker.build_status(score, stage, lives, in_game)
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.present_fb.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.present_fb);
        }
    }
}
