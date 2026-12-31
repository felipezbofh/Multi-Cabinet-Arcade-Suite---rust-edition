//! Standalone native Rust Galaga (224x288) integrated from `/Users/felipe/Downloads/galaga_rust`
//! with Apple Metal GPU framebuffer offload (`gpu_shared::GpuAccelerator`).

use crate::common::{wants_start, ScoreTracker};
use crate::galaga_ref::audio::SAMPLE_RATE as GALAGA_SAMPLE_RATE;
use crate::galaga_ref::engine::{
    GalagaGame as RefGalaga, GameInputs, GameMode, SCREEN_HEIGHT, SCREEN_WIDTH,
};
use crate::gpu_shared::GpuAccelerator;
use arcade_core::{
    ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId, InputState,
};

const STEP_DT: f32 = 1.0 / 60.0;

pub struct GalagaGame {
    inner: RefGalaga,
    gpu: GpuAccelerator,
    present_fb: Vec<u8>,
    tracker: ScoreTracker,
    accum: f32,
}

impl Default for GalagaGame {
    fn default() -> Self {
        Self::new()
    }
}

impl GalagaGame {
    pub fn new() -> Self {
        let inner = RefGalaga::new(true);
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
    fn move_dirs(inp: &InputState) -> (bool, bool) {
        let left = inp.left || inp.axis_x < -0.35;
        let right = inp.right || inp.axis_x > 0.35;
        (left, right)
    }

    fn push_resampled_pcm(src: &[f32], target_rate: u32, dst: &mut Vec<f32>) {
        if src.is_empty() {
            return;
        }
        if target_rate == GALAGA_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / GALAGA_SAMPLE_RATE as f64;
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

impl ArcadeGame for GalagaGame {
    fn id(&self) -> GameId {
        GameId::Galaga
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefGalaga::new(true);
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
            let in_name_entry = self.inner.mode == GameMode::NameEntry;
            let (left, right) = Self::move_dirs(ctx.input);
            let (p2_left, p2_right) = Self::move_dirs(ctx.p2_input);
            let fire = if in_attract {
                false
            } else if in_name_entry {
                ctx.input.action1_just || ctx.input.start_just || ctx.input.pointer_click
            } else {
                ctx.input.action1 || ctx.input.action2 || ctx.input.pointer_click
            };
            let p2_fire = ctx.p2_input.action1 || ctx.p2_input.action2;

            let first_step = steps == 0;
            let start2 = in_attract && first_step && ctx.p2_input.start_just;
            let start1 = in_attract && first_step && !start2 && wants_start(ctx);

            let inputs = GameInputs {
                left,
                right,
                fire,
                p2_left,
                p2_right,
                p2_fire,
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
