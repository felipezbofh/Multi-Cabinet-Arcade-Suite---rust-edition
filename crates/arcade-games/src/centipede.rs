//! Standalone native Rust Centipede (240x256) integrated from `/Users/felipe/Downloads/centiped`
//! with Apple Metal GPU framebuffer offload (`gpu_shared::GpuAccelerator`).

use crate::centipede_ref::audio::SAMPLE_RATE as CENTIPEDE_SAMPLE_RATE;
use crate::centipede_ref::engine::{
    CentipedeGame as RefCentipede, GameInputs, GameMode, SCREEN_HEIGHT, SCREEN_WIDTH,
};
use crate::common::{wants_start, ScoreTracker};
use crate::gpu_shared::GpuAccelerator;
use arcade_core::{ArcadeGame, Canvas, ControllerProfileKind, FrameStatus, GameContext, GameId};

const STEP_DT: f32 = 1.0 / 60.0;

pub struct CentipedeGame {
    inner: RefCentipede,
    gpu: GpuAccelerator,
    present_fb: Vec<u8>,
    tracker: ScoreTracker,
    accum: f32,
}

impl Default for CentipedeGame {
    fn default() -> Self {
        Self::new()
    }
}

impl CentipedeGame {
    pub fn new() -> Self {
        let inner = RefCentipede::new(true);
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

    fn push_pcm(src: &[f32], target_rate: u32, dst: &mut Vec<f32>) {
        if src.is_empty() {
            return;
        }
        if target_rate == CENTIPEDE_SAMPLE_RATE || target_rate == 0 {
            dst.extend_from_slice(src);
            return;
        }
        let ratio = target_rate as f64 / CENTIPEDE_SAMPLE_RATE as f64;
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

impl ArcadeGame for CentipedeGame {
    fn id(&self) -> GameId {
        GameId::Centipede
    }

    fn reset(&mut self) {
        let hi = self.inner.high_score;
        self.inner = RefCentipede::new(true);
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
            let first_step = steps == 0;
            let start2 = in_attract && first_step && ctx.p2_input.start_just;
            let start1 = in_attract && first_step && !start2 && wants_start(ctx);

            let inp = ctx.input;
            let p2 = ctx.p2_input;
            let mx = if inp.left && !inp.right {
                -1.0
            } else if inp.right && !inp.left {
                1.0
            } else {
                inp.axis_x
            };
            let my = if inp.up && !inp.down {
                -1.0
            } else if inp.down && !inp.up {
                1.0
            } else {
                inp.axis_y
            };
            let p2_mx = if p2.left && !p2.right {
                -1.0
            } else if p2.right && !p2.left {
                1.0
            } else {
                p2.axis_x
            };
            let p2_my = if p2.up && !p2.down {
                -1.0
            } else if p2.down && !p2.up {
                1.0
            } else {
                p2.axis_y
            };

            let inputs = GameInputs {
                move_x: mx.clamp(-1.0, 1.0),
                move_y: my.clamp(-1.0, 1.0),
                fire: !in_attract && (inp.action1 || inp.action2 || inp.pointer_click),
                p2_move_x: p2_mx.clamp(-1.0, 1.0),
                p2_move_y: p2_my.clamp(-1.0, 1.0),
                p2_fire: !in_attract && (p2.action1 || p2.action2),
                start1,
                start2,
                coin1: false,
                coin2: false,
            };

            self.inner.step_frame(inputs);
            Self::push_pcm(&self.inner.audio_samples, ctx.sample_rate, ctx.pcm_out);
            steps += 1;
        }

        if steps > 0 {
            self.present_fb.copy_from_slice(&self.inner.framebuffer);
            self.gpu
                .process_rgba_frame(&mut self.present_fb, SCREEN_WIDTH, SCREEN_HEIGHT, false);
        }

        let in_game = self.inner.mode != GameMode::Attract;
        let cur = self.inner.cur_player();
        self.tracker.build_status(
            u64::from(cur.score),
            u32::from(cur.wave.max(1)),
            i32::from(cur.lives),
            in_game,
        )
    }

    fn render(&self, canvas: &mut Canvas, _profile: ControllerProfileKind) {
        if self.present_fb.len() == canvas.pixels.len() {
            canvas.pixels.copy_from_slice(&self.present_fb);
        }
    }
}
